//! `resolveConfig` of the vitest plugin, for a config whose value nitpicker loaded. A function config comes as the list
//! of what it answers, which knip reads the same way. Refused are aliases, projects named by glob and an `index.html`.
use super::{Options, config_input, dependency, text, truthy};
use crate::typescript::knip::scripts::text_join;
use serde_json::{Value, json};
use std::path::Path;

const BENCHMARKS: &str = "**/*.bench.?(c|m)[jt]s?(x)";
const MOCKS: &str = "**/__mocks__/**/*.?(c|m)[jt]s?(x)";
const TESTS: &str = "**/*.{bench,test,test-d,spec,spec-d}.?(c|m)[jt]s?(x)";

const REPORTERS: &str = "agent basic blob default dot github-actions hanging-process html json junit minimal tap \
tap-flat tree verbose";

/// `DEFAULT_EXTENSIONS` of `constants.ts`.
const EXTENSIONS: &str = ".js .mjs .cjs .jsx .ts .tsx .mts .cts";

pub(super) fn resolve_config(value: &Value, options: &Options) -> Option<Vec<Value>> {
    let configs = configs_in(value);
    let mut inputs = vec![entry(&text_join(options.cwd, "src/vite-env.d.ts"))];
    for project in configs.iter().flat_map(|config| projects(&config["test"])) {
        if project.is_string() {
            return None;
        }
        if let Some(extended) = project["extends"].as_str() {
            inputs.push(config_input("vitest", text(&json!(extended))?));
        }
    }
    for config in configs {
        inputs.extend(inputs_of(config, options)?);
    }
    Some(inputs)
}

/// `getConfigs`: the configs and the projects that they hold.
fn configs_in(value: &Value) -> Vec<&Value> {
    let mut found = Vec::new();
    for config in items(value).into_iter().filter(|config| config.is_object()) {
        found.push(config);
        found.extend(projects(&config["test"]).filter(|project| !project.is_string()));
    }
    found
}

/// `[value ?? []].flat()`.
fn items(value: &Value) -> Vec<&Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(items) => items.iter().collect(),
        other => vec![other],
    }
}

fn projects(test: &Value) -> impl Iterator<Item = &Value> {
    test["projects"].as_array().into_iter().flatten()
}

fn entry(specifier: &str) -> Value {
    json!({ "type": "entry", "specifier": specifier })
}

fn resolved_in(dir: &str, specifier: &Value) -> Option<Value> {
    Some(json!({ "type": "deferResolve", "specifier": text(specifier)?, "dir": dir }))
}

/// `toAbsolute` of a folder that a config names.
fn folder(value: &Value, from: &str) -> Option<String> {
    match value {
        Value::Null => Some(from.to_string()),
        Value::String(path) if path.starts_with('/') => Some(path.clone()),
        Value::String(path) => Some(text_join(from, path)),
        _ => None,
    }
}

fn inputs_of(config: &Value, options: &Options) -> Option<Vec<Value>> {
    let root = folder(&config["root"], options.cwd)?;
    let has_alias = [&config["resolve"]["alias"], &config["test"]["alias"]]
        .into_iter()
        .any(|alias| truthy(alias) && *alias != json!({}) && *alias != json!([]));
    if has_alias || Path::new(&text_join(&root, "index.html")).exists() {
        return None;
    }
    let test = &config["test"];
    let test_root = folder(&test["root"], options.cwd)?;
    let mut inputs = if truthy(test) {
        test_files(test, &test_root, options)?
    } else {
        Vec::new()
    };
    for name in items(&config["resolve"]["dedupe"]) {
        inputs.push(optional(text(name)?));
    }
    for name in items(&config["optimizeDeps"]["include"]) {
        let id = text(name)?.split('>').next().unwrap_or_default().trim().to_string();
        inputs.extend(crate::typescript::knip::follow::handle::package_name(&id).map(optional));
    }
    let external = config["ssr"]["external"].as_array().into_iter().flatten();
    inputs.extend(external.filter_map(Value::as_str).map(optional));
    for extension in items(&config["resolve"]["extensions"]) {
        let extension = extension.as_str()?;
        if extension.starts_with('.') && !EXTENSIONS.split(' ').any(|known| known == extension) {
            inputs.push(entry(&format!("src/**/*{extension}")));
        }
    }
    inputs.extend(packages(config, &test_root, options)?);
    let library = &config["build"]["lib"]["entry"];
    let library: Vec<&Value> = match library {
        Value::Object(entries) => entries.values().collect(),
        other => items(other),
    };
    for file in library {
        inputs.push(entry(&text_join(&test_root, file.as_str()?)));
    }
    Some(inputs)
}

fn optional(name: &str) -> Value {
    json!({ "type": "dependency", "specifier": name, "optional": true })
}

/// The entry patterns of the tests, their benchmarks and mocks.
fn test_files(test: &Value, root: &str, options: &Options) -> Option<Vec<Value>> {
    let dir = match &test["dir"] {
        dir if truthy(dir) => folder(dir, root)?,
        _ => root.to_string(),
    };
    let mut patterns = Vec::new();
    let fallback = json!(BENCHMARKS);
    if truthy(&test["include"]) {
        let benchmarks = &test["benchmark"]["include"];
        let benchmarks = if benchmarks.is_null() { &fallback } else { benchmarks };
        for pattern in items(&test["include"]).into_iter().chain(items(benchmarks)) {
            patterns.push(pattern.as_str()?);
        }
        patterns.retain(|pattern| !pattern.starts_with('!'));
    } else {
        match options.own_entry {
            Some(own) => patterns.extend(own.iter().map(String::as_str)),
            None => patterns.push(TESTS),
        }
    }
    let mut inputs: Vec<Value> = patterns
        .iter()
        .map(|pattern| entry(&text_join(&dir, pattern)))
        .collect();
    if options.own_entry.is_none() {
        inputs.push(entry(&text_join(root, MOCKS)));
    }
    Some(inputs)
}

/// `findConfigDependencies`.
fn packages(config: &Value, root: &str, options: &Options) -> Option<Vec<Value>> {
    let test = &config["test"];
    let mut inputs = Vec::new();
    if !truthy(test) {
        return Some(inputs);
    }
    let environment = &test["environment"];
    if truthy(environment) && environment != "node" {
        let name = text(environment)?;
        inputs.push(if name.starts_with(['.', '/']) {
            json!({ "type": "deferResolve", "specifier": name })
        } else {
            dependency(&json!(environment_package(name)))?
        });
    }
    for reporter in items(&test["reporters"]) {
        let reporter = reporter
            .as_array()
            .map_or(reporter, |pair| pair.first().unwrap_or(&Value::Null));
        let Some(name) = reporter
            .as_str()
            .filter(|name| !REPORTERS.split_whitespace().any(|known| known == *name))
        else {
            continue;
        };
        inputs.push(if name.starts_with(['.', '/']) {
            resolved_in(root, reporter)?
        } else {
            dependency(reporter)?
        });
    }
    let coverage = &test["coverage"];
    if truthy(coverage) && (coverage["enabled"] != false || truthy(&coverage["provider"])) {
        let provider = coverage["provider"].as_str().unwrap_or("v8");
        inputs.push(dependency(&json!(format!("@vitest/coverage-{provider}")))?);
    }
    for file in items(&test["setupFiles"]) {
        inputs.push(resolved_in(root, file)?);
    }
    for file in items(&test["snapshotSerializers"]) {
        inputs.push(resolved_in(root, file)?);
    }
    let dir = crate::typescript::knip::configs::dirname(options.config_file);
    for file in items(&test["globalSetup"]) {
        inputs.push(resolved_in(&dir, file)?);
    }
    let workspace = test["workspace"].as_array().into_iter().flatten();
    for nested in workspace.chain(projects(test)).filter(|nested| !nested.is_string()) {
        inputs.extend(packages(nested, root, options)?);
    }
    Some(inputs)
}

/// `getEnvSpecifier`.
fn environment_package(name: &str) -> String {
    match name {
        "jsdom" | "happy-dom" => name.to_string(),
        "edge-runtime" => "@edge-runtime/vm".to_string(),
        other => format!("vitest-environment-{other}"),
    }
}
