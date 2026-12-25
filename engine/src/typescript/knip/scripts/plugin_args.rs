//! knip's `binaries/plugins.js`: a binary that a plugin describes with `args`, read with that description.
use super::command::{Arg, Context, Inputs, dir_option, extract_binary, from_args, input, text_input, to_word_args};
use super::command::{Overrides, values, with};
use super::hooks;
use super::table::{PluginArgs, table};
use super::text::js::Js;
use super::text::parse_args::{Owned, parse_owned};
use serde_json::{Value, json};

/// `None` when no plugin describes `binary`; `Some(None)` when knip's answer is not known here.
pub fn resolve(binary: &str, words: &[Arg], context: &Context) -> Option<Option<Inputs>> {
    let args = table().binaries.get(binary)?;
    Some(resolve_with(binary, args, words, context))
}

fn resolve_with(binary: &str, plugin: &PluginArgs, words: &[Arg], context: &Context) -> Option<Inputs> {
    let dir = dir_option(context);
    let located = |input: Value| match &dir {
        Some(dir) => with(input, "dir", json!(dir)),
        None => input,
    };
    let values = values(words);
    let args = match &plugin.args {
        Some(digest) => hooks::args(&plugin.plugin, digest, &values)?,
        None => values,
    };
    let parsed = parse_owned(&args, &options(plugin))?;
    let positionals = parsed.get("_").flat();
    let mut inputs = vec![located(text_input("binary", binary))];
    let first = positionals.first().cloned().unwrap_or(Js::Undefined);
    if plugin.positional && first.truthy() {
        let id = first.text()?;
        inputs.push(if is_glob_like(id) {
            text_input("entry", id)
        } else if id.contains("node_modules/.bin/") {
            text_input("binary", &extract_binary(id))
        } else {
            with(text_input("deferResolveEntry", id), "optional", json!(true))
        });
    }
    let mut resolved: Vec<Js> = Vec::new();
    for key in &plugin.resolve {
        for value in parsed.get(key).flat() {
            if value.truthy() && !resolved.contains(&value) {
                resolved.push(value);
            }
        }
    }
    for id in resolved {
        inputs.push(input("deferResolve", &id)?);
    }
    if plugin.node_import_args && parsed.get("import").truthy() {
        for id in parsed.get("import").flat() {
            inputs.push(input("deferResolve", &id)?);
        }
    }
    inputs.extend(resolved_from_args(plugin, &parsed, &args, words, context)?);
    for (key, function) in config_keys(&plugin.config) {
        let value = parsed.get(&key);
        if !value.truthy() {
            continue;
        }
        let path = value.text()?;
        let specifier = match &function {
            Some(digest) => hooks::config_path(&plugin.plugin, digest, path)?,
            None => path.to_string(),
        };
        inputs.push(located(
            json!({ "type": "config", "specifier": specifier, "pluginName": plugin.plugin }),
        ));
    }
    if let Some(digest) = &plugin.resolve_inputs {
        inputs.extend(hooks::resolve_inputs(&plugin.plugin, digest, &parsed, context)?);
    }
    Some(inputs)
}

fn resolved_from_args(
    plugin: &PluginArgs,
    parsed: &Js,
    args: &[String],
    words: &[Arg],
    context: &Context,
) -> Option<Inputs> {
    match &plugin.from_args {
        Value::String(digest) => {
            let values = hooks::from_args(&plugin.plugin, digest, parsed, args)?;
            from_args(&to_word_args(&values, words)?, context, Overrides::default())
        }
        Value::Array(keys) => {
            let mut args = Vec::new();
            for key in keys.iter().filter_map(Value::as_str) {
                for value in parsed.get(key).flat().into_iter().filter(Js::truthy) {
                    args.push(Arg::Text(value.text()?.to_string()));
                }
            }
            from_args(&args, context, Overrides::default())
        }
        _ => Some(Vec::new()),
    }
}

fn config_keys(config: &Value) -> Vec<(String, Option<String>)> {
    match config {
        Value::Bool(true) => vec![("config".to_string(), None)],
        Value::Array(items) => items
            .iter()
            .filter_map(|item| match item {
                Value::String(key) => Some((key.clone(), None)),
                Value::Array(pair) => {
                    let digest = pair.get(1).and_then(Value::as_str).unwrap_or_default().to_string();
                    pair.first()
                        .and_then(Value::as_str)
                        .map(|key| (key.to_string(), Some(digest)))
                }
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn options(plugin: &PluginArgs) -> Owned {
    let mut string: Vec<String> = Vec::new();
    if plugin.node_import_args {
        string.push("import".to_string());
    }
    if plugin.config == Value::Bool(true) {
        string.push("config".to_string());
    }
    string.extend(plugin.string.iter().cloned());
    let mut boolean: Vec<String> = ["quiet", "verbose", "watch"]
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    boolean.extend(plugin.boolean.iter().cloned());
    let mut alias: Vec<(String, Vec<String>)> = Vec::new();
    let mut add = |key: &str, names: Vec<String>| match alias.iter_mut().find(|(existing, _)| existing == key) {
        Some((_, existing)) => *existing = names,
        None => alias.push((key.to_string(), names)),
    };
    if plugin.node_import_args {
        let loaders = ["r", "experimental-loader", "require", "loader"];
        add("import", loaders.iter().map(|name| (*name).to_string()).collect());
    }
    if plugin.config == Value::Bool(true) {
        add("config", vec!["c".to_string()]);
    }
    for (key, names) in &plugin.alias {
        add(key, names.clone());
    }
    Owned {
        string,
        boolean,
        alias,
        double_dash: true,
    }
}

fn is_glob_like(id: &str) -> bool {
    id.starts_with('!') || id.contains(['*', '+', '\\', '(', '|', '{', '^', '$'])
}
