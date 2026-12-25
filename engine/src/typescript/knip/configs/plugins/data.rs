//! `resolveConfig` of knip plugins whose configs are usually YAML or `…rc` files and that only list package names.
//! Each refuses (`None`) the shapes where knip's code would throw or hand on something that is no text.
use super::{Options, text, truthy};
use serde_json::{Value, json};

pub const PORTED: [&str; 12] = [
    "commitizen",
    "commitlint",
    "linthtml",
    "mdxlint",
    "npm-package-json-lint",
    "nyc",
    "pnpm",
    "semantic-release",
    "stylelint",
    "svgr",
    "swc",
    "yarn",
];

pub fn resolve_config(plugin: &str, config: &Value, options: &Options) -> Option<Vec<Value>> {
    if !config.is_object() {
        return None;
    }
    match plugin {
        "commitizen" => Some(match config.get("path").filter(|path| truthy(path)) {
            Some(path) => vec![input("dependency", path)?],
            None => Vec::new(),
        }),
        "commitlint" => commitlint(config),
        "linthtml" => {
            let ids = [flat(config.get("extends"))?, flat(config.get("plugins"))?].concat();
            ids.into_iter().map(|id| input("deferResolve", id)).collect()
        }
        "mdxlint" => mdxlint(config),
        "npm-package-json-lint" => Some(match config.get("extends").filter(|id| truthy(id)) {
            Some(id) => vec![input("dependency", id)?],
            None => Vec::new(),
        }),
        "nyc" => {
            let ids = [flat(config.get("extends"))?, flat(config.get("require"))?].concat();
            ids.into_iter().map(|id| input("deferResolve", id)).collect()
        }
        "pnpm" => {
            let extensions = config
                .get("pnpm")
                .and_then(|pnpm| pnpm.get("packageExtensions"))
                .filter(|v| truthy(v));
            Some(
                [
                    entries(options.entry),
                    package_extensions(extensions.or_else(|| config.get("packageExtensions")))?,
                ]
                .concat(),
            )
        }
        "yarn" => yarn(config, options.entry),
        "semantic-release" => semantic_release(config),
        "stylelint" => stylelint(config, 0),
        "svgr" => svgr(config),
        "swc" => swc(config),
        _ => None,
    }
}

fn input(kind: &str, id: &Value) -> Option<Value> {
    Some(json!({ "type": kind, "specifier": text(id)? }))
}

/// `[value ?? []].flat()`: no value, a text or a list of texts.
fn flat(value: Option<&Value>) -> Option<Vec<&Value>> {
    match value {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(Value::Array(items)) => items.iter().all(Value::is_string).then(|| items.iter().collect()),
        Some(item @ Value::String(_)) => Some(vec![item]),
        Some(_) => None,
    }
}

/// `[value].flat()` of a value that is truthy.
fn flat_truthy(value: Option<&Value>) -> Option<Vec<&Value>> {
    match value.filter(|value| truthy(value)) {
        None => Some(Vec::new()),
        Some(Value::Array(items)) => Some(items.iter().collect()),
        Some(item) => Some(vec![item]),
    }
}

fn commitlint(config: &Value) -> Option<Vec<Value>> {
    let mut ids = Vec::new();
    for id in flat_truthy(config.get("extends"))? {
        let id = id.as_str()?;
        let full = id.starts_with('@') || id.starts_with("commitlint-config-");
        ids.push(if full {
            id.to_string()
        } else {
            format!("commitlint-config-{id}")
        });
    }
    for id in flat_truthy(config.get("plugins"))? {
        if let Value::String(id) = id {
            ids.push(id.clone());
        }
    }
    if let Some(formatter) = config.get("formatter").filter(|value| truthy(value)) {
        ids.push(formatter.as_str()?.to_string());
    }
    match config.get("parserPreset").filter(|value| truthy(value)) {
        Some(Value::String(preset)) => ids.push(preset.clone()),
        Some(preset @ Value::Object(_)) => {
            if let Some(path) = preset.get("path").filter(|value| truthy(value)) {
                ids.push(path.as_str()?.to_string());
            }
        }
        _ => {}
    }
    ids.into_iter().map(|id| input("dependency", &json!(id))).collect()
}

fn mdxlint(config: &Value) -> Option<Vec<Value>> {
    let plugins = match config.get("plugins") {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(Value::Array(plugins)) => plugins,
        Some(_) => return None,
    };
    let mut inputs = Vec::new();
    for plugin in plugins {
        let id = match plugin {
            Value::String(id) => id,
            Value::Array(items) => match items.first() {
                Some(Value::String(id)) => id,
                _ => continue,
            },
            _ => continue,
        };
        let internal = (id.starts_with('.') || id.starts_with('/')) && !id.contains("node_modules");
        let keep = internal || id.starts_with("remark-") || id.starts_with("mdxlint-");
        let id = if keep { id.clone() } else { format!("remark-{id}") };
        inputs.push(input("deferResolve", &json!(id))?);
    }
    Some(inputs)
}

fn entries(ids: &[String]) -> Vec<Value> {
    ids.iter()
        .map(|id| json!({ "type": "entry", "specifier": id }))
        .collect()
}

fn yarn(config: &Value, entry: &[String]) -> Option<Vec<Value>> {
    let mut inputs = entries(entry);
    if let Some(Value::Array(plugins)) = config.get("plugins") {
        for plugin in plugins {
            match plugin {
                Value::String(_) => inputs.push(input("entry", plugin)?),
                Value::Null => return None,
                other => {
                    if let Some(path @ Value::String(_)) = other.get("path") {
                        inputs.push(input("entry", path)?);
                    }
                }
            }
        }
    }
    if let Some(path) = config.get("yarnPath").filter(|value| truthy(value)) {
        inputs.push(input("entry", path)?);
    }
    inputs.extend(package_extensions(config.get("packageExtensions"))?);
    Some(inputs)
}

/// The peer dependencies `packageExtensions` adds (optional where the meta says so).
fn package_extensions(extensions: Option<&Value>) -> Option<Vec<Value>> {
    let mut inputs = Vec::new();
    let Some(extensions) = extensions.filter(|value| truthy(value)) else {
        return Some(inputs);
    };
    for extension in extensions.as_object()?.values() {
        let extension = extension.as_object()?;
        let Some(peers) = extension.get("peerDependencies").filter(|value| truthy(value)) else {
            continue;
        };
        let meta = match extension.get("peerDependenciesMeta") {
            None | Some(Value::Null) => None,
            Some(Value::Object(meta)) => Some(meta),
            Some(_) => return None,
        };
        for name in peers.as_object()?.keys() {
            let optional = match meta.and_then(|meta| meta.get(name)) {
                None | Some(Value::Null) => false,
                Some(Value::Object(fields)) => fields.get("optional") == Some(&Value::Bool(true)),
                Some(_) => return None,
            };
            let mut input = input("dependency", &json!(name))?;
            if optional {
                input["optional"] = json!(true);
            }
            inputs.push(input);
        }
    }
    Some(inputs)
}

const RELEASE_BUILT_IN: [&str; 4] = [
    "@semantic-release/commit-analyzer",
    "@semantic-release/github",
    "@semantic-release/npm",
    "@semantic-release/release-notes-generator",
];

fn semantic_release(config: &Value) -> Option<Vec<Value>> {
    let plugins = match config.get("plugins") {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(Value::Array(plugins)) => plugins,
        Some(_) => return None,
    };
    let mut inputs = Vec::new();
    for plugin in plugins {
        let id = match plugin {
            Value::Array(items) => items.first()?,
            other => other,
        };
        if !RELEASE_BUILT_IN.contains(&id.as_str()?) {
            inputs.push(input("deferResolve", id)?);
        }
    }
    Some(inputs)
}

fn stylelint(config: &Value, depth: usize) -> Option<Vec<Value>> {
    let config = config.as_object()?;
    if depth > 64 {
        return None;
    }
    let mut inputs = Vec::new();
    for id in flat_truthy(config.get("extends"))? {
        match id {
            Value::String(_) => inputs.push(input("deferResolve", id)?),
            Value::Object(_) => inputs.extend(stylelint(id, depth + 1)?),
            _ => return None,
        }
    }
    for plugin in list(config.get("plugins"))? {
        if plugin.is_string() {
            inputs.push(input("deferResolve", plugin)?);
        }
    }
    if let Some(syntax @ Value::String(_)) = config.get("customSyntax") {
        inputs.push(input("deferResolve", syntax)?);
    }
    for item in list(config.get("overrides"))? {
        inputs.extend(stylelint(item, depth + 1)?);
    }
    Some(inputs)
}

/// `for (const item of value ?? [])` over a list; other iterables are refused.
fn list(value: Option<&Value>) -> Option<&[Value]> {
    match value {
        None | Some(Value::Null) => Some(&[]),
        Some(Value::Array(items)) => Some(items),
        Some(_) => None,
    }
}

fn svgr(config: &Value) -> Option<Vec<Value>> {
    let plugins = match config.get("plugins").filter(|value| truthy(value)) {
        None => return Some(Vec::new()),
        Some(plugins) => plugins.as_array()?,
    };
    plugins
        .iter()
        .filter(|plugin| plugin.is_string())
        .map(|id| input("dependency", id))
        .collect()
}

fn swc(config: &Value) -> Option<Vec<Value>> {
    let jsc = config.get("jsc").filter(|value| !value.is_null());
    let experimental = jsc
        .and_then(|jsc| jsc.get("experimental"))
        .filter(|value| !value.is_null());
    let mut ids: Vec<&Value> = Vec::new();
    for plugin in list(experimental.and_then(|experimental| experimental.get("plugins")))? {
        ids.push(plugin.as_array()?.first()?);
    }
    let helpers = json!("@swc/helpers");
    if jsc.and_then(|jsc| jsc.get("externalHelpers")).is_some_and(truthy) {
        ids.push(&helpers);
    }
    let mut seen: Vec<&Value> = Vec::new();
    for id in ids {
        if !seen.contains(&id) {
            seen.push(id);
        }
    }
    seen.into_iter()
        .filter(|id| truthy(id))
        .map(|id| input("dependency", id))
        .collect()
}
