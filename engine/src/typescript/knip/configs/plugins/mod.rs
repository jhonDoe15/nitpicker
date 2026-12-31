//! The `resolveConfig` functions of the knip plugins whose config files are plain data or loaded for them, ported. Each answers the
//! inputs knip adds for one loaded config, or `None` where knip would read it otherwise (or throw).
use crate::typescript::knip::configs::truthy;
use crate::typescript::knip::scripts::{ScriptsOrigin, inputs_from_scripts};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

mod data;
mod github;
mod vitest;

const PORTED: [&str; 8] = [
    "biome",
    "changesets",
    "lint-staged",
    "nest",
    "prettier",
    "tsx",
    "typescript",
    "vitest",
];

pub fn is_ported(plugin: &str) -> bool {
    PORTED.contains(&plugin) || data::PORTED.contains(&plugin) || github::PORTED.contains(&plugin)
}

pub struct Options<'a> {
    pub cwd: &'a str,
    pub is_manifest: bool,
    pub origin: ScriptsOrigin<'a>,
    pub entry: &'a [String],
    /// The entry patterns that the knip config gives the plugin.
    pub own_entry: Option<&'a [String]>,
    pub config_file: &'a str,
    pub production: bool,
}

pub fn resolve_config(plugin: &str, config: &Value, options: &Options) -> Option<Vec<Value>> {
    match plugin {
        "typescript" => typescript(config, options),
        "changesets" => changesets(config),
        "nest" => match config.get("collection") {
            Some(id) if truthy(id) => Some(vec![dependency(id)?]),
            _ => Some(Vec::new()),
        },
        "biome" => biome(config),
        "lint-staged" => lint_staged(config, options),
        "prettier" => prettier(config, options),
        "tsx" => Some(tsx(config)),
        "vitest" => vitest::resolve_config(config, options),
        "github-action" | "github-actions" => github::resolve_config(plugin, config, options),
        _ => data::resolve_config(plugin, config, options),
    }
}

/// A specifier knip goes on to resolve: a non-empty text, or the config is left to knip.
fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.is_empty())
}

fn dependency(id: &Value) -> Option<Value> {
    Some(json!({ "type": "dependency", "specifier": text(id)? }))
}

fn config_input(plugin: &str, specifier: &str) -> Value {
    json!({ "type": "config", "specifier": specifier, "pluginName": plugin })
}

fn typescript(config: &Value, options: &Options) -> Option<Vec<Value>> {
    let mut inputs = Vec::new();
    if let Some(extends) = config.get("extends").filter(|value| truthy(value)) {
        let list = match extends {
            Value::Array(items) => items.iter().collect(),
            other => vec![other],
        };
        for specifier in list {
            inputs.push(config_input("typescript", text(specifier)?));
        }
    }
    match config.get("references") {
        None | Some(Value::Null) => {}
        Some(Value::Array(references)) => {
            for reference in references {
                let path = reference.get("path")?.as_str()?;
                if path.ends_with(".json") {
                    inputs.push(config_input("typescript", text(&json!(path))?));
                }
            }
        }
        Some(_) => return None,
    }
    let Some(compiler) = config.get("compilerOptions").filter(|value| truthy(value)) else {
        return Some(inputs);
    };
    match compiler.get("types") {
        None | Some(Value::Null) => {}
        Some(Value::Array(types)) => {
            for id in types {
                let input =
                    json!({ "type": "deferResolve", "specifier": text(id)?, "isTypeOnly": true, "dir": options.cwd });
                inputs.push(input);
            }
        }
        Some(_) => return None,
    }
    if let Some(Value::Array(plugins)) = compiler.get("plugins") {
        for plugin in plugins {
            let name = match plugin {
                Value::Object(fields) => fields.get("name")?,
                Value::Array(_) => return None,
                Value::Null => return None,
                _ => return None,
            };
            inputs.push(json!({ "type": "deferResolve", "specifier": text(name)? }));
        }
    }
    if compiler.get("importHelpers").is_some_and(truthy) {
        inputs.push(json!({ "type": "deferResolve", "specifier": "tslib" }));
    }
    if let Some(source) = compiler.get("jsxImportSource").filter(|value| truthy(value)) {
        inputs.push(json!({ "type": "dependency", "specifier": text(source)?, "production": true }));
    }
    Some(inputs)
}

/// The test files of a manifest with a script that runs `tsx --test`.
fn tsx(manifest: &Value) -> Vec<Value> {
    static RUNS_TESTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|\s)tsx\s(.*)--test").expect("tsx --test"));
    let scripts = manifest.get("scripts").and_then(Value::as_object);
    let mut scripts = scripts.into_iter().flat_map(|scripts| scripts.values());
    if !scripts.any(|script| script.as_str().is_some_and(|script| RUNS_TESTS.is_match(script))) {
        return Vec::new();
    }
    let patterns = [
        "**/*{.,-,_}test.?(c|m)(j|t)s",
        "**/test-*.?(c|m)(j|t)s",
        "**/test.?(c|m)(j|t)s",
        "**/test/**/*.?(c|m)(j|t)s",
    ];
    let entry = |pattern: &&str| json!({ "type": "entry", "specifier": pattern });
    patterns.iter().map(entry).collect()
}

fn changesets(config: &Value) -> Option<Vec<Value>> {
    let mut inputs = Vec::new();
    match config.get("changelog") {
        Some(Value::Array(items)) => inputs.push(dependency(items.first().unwrap_or(&Value::Null))?),
        Some(Value::String(id)) => inputs.push(dependency(&json!(id))?),
        _ => {}
    }
    match config.get("$schema") {
        None | Some(Value::Null) => {}
        Some(Value::String(schema)) if schema.contains("node_modules/") => {
            inputs.push(json!({ "type": "dependency", "specifier": package_from_path(schema)? }));
        }
        Some(Value::String(_)) => {}
        Some(_) => return None,
    }
    Some(inputs)
}

/// `getPackageNameFromFilePath` of knip for a path inside `node_modules`.
pub fn package_from_path(value: &str) -> Option<String> {
    let name = value.strip_prefix("file://").unwrap_or(value);
    if name.contains("node_modules/.bin/") || name.contains('\\') {
        return None;
    }
    let mut last = None;
    for (at, _) in name.match_indices("node_modules/") {
        let rest = &name[at + "node_modules/".len()..];
        let first = rest.split('/').next().unwrap_or_default();
        let segment = match rest.split('/').nth(1) {
            Some(second) if first.starts_with('@') && first.len() > 1 && !second.is_empty() => {
                format!("{first}/{second}")
            }
            _ => first.to_string(),
        };
        if !segment.is_empty() {
            last = Some(segment);
        }
    }
    match last {
        Some(name) if name == ".store" => None,
        Some(name) => Some(name),
        None => Some(name.to_string()),
    }
}

fn biome(config: &Value) -> Option<Vec<Value>> {
    let list = match config.get("extends") {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::String(item)) => vec![json!(item)],
        _ => Vec::new(),
    };
    let mut inputs = Vec::new();
    for specifier in list {
        let specifier = text(&specifier)?;
        if specifier == "//" {
            return None;
        }
        inputs.push(config_input("biome", specifier));
    }
    Some(inputs)
}

fn lint_staged(config: &Value, options: &Options) -> Option<Vec<Value>> {
    let Value::Object(entries) = config else {
        return if truthy(config) { None } else { Some(Vec::new()) };
    };
    if entries.keys().any(|key| key.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let mut inputs = Vec::new();
    for (key, entry) in entries {
        if key.starts_with('_') {
            continue;
        }
        let scripts = scripts_of(entry);
        inputs.extend(inputs_from_scripts(&scripts, &options.origin)?);
    }
    Some(inputs)
}

fn scripts_of(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(items) => items.iter().flat_map(scripts_of).collect(),
        Value::String(_) => vec![value.clone()],
        _ => Vec::new(),
    }
}

fn prettier(config: &Value, options: &Options) -> Option<Vec<Value>> {
    if !options.is_manifest {
        return None;
    }
    if let Value::String(id) = config {
        return Some(vec![json!({ "type": "deferResolve", "specifier": text(&json!(id))? })]);
    }
    let mut inputs = Vec::new();
    let mut add = |options: &Value| {
        if let Some(Value::Array(plugins)) = options.get("plugins") {
            for plugin in plugins {
                if let Value::String(id) = plugin {
                    inputs.push(json!({ "type": "dependency", "specifier": id }));
                }
            }
        }
    };
    add(config);
    match config.get("overrides") {
        Some(Value::Array(overrides)) => {
            for item in overrides {
                if !item.is_object() {
                    return None;
                }
                if let Some(nested) = item.get("options").filter(|value| truthy(value)) {
                    add(nested);
                }
            }
        }
        Some(value) if truthy(value) => return None,
        _ => {}
    }
    if inputs.iter().any(|input| input["specifier"] == "") {
        return None;
    }
    Some(inputs)
}

#[cfg(test)]
mod tests;
