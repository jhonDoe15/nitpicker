//! What knip's `runPlugin` adds from a plugin's config file when the file is plain data (JSON or JSONC, or a
//! `package.json` key) and the plugin's `resolveConfig` is ported: the inputs it names, with `containingFile`, and
//! the further config files it points to, which are kept apart in `configs`.
mod load;
mod plugins;
mod yaml;

#[cfg(test)]
mod tests;

pub(super) use load::strip_json_comments;

use super::enable::Workspace;
use super::scripts::{ScriptsOrigin, absolute, text_join};
use super::table::Plugin;
pub use plugins::package_from_path;
use serde_json::{Value, json};
use std::io::BufRead;

#[derive(Default)]
pub struct Found {
    pub inputs: Vec<Value>,
    pub configs: Vec<Value>,
}

/// Whether this port reads the plugin's config files at all.
pub fn is_ported(plugin: &Plugin) -> bool {
    plugin.resolve_config && !plugin.resolve_from_ast && plugins::is_ported(&plugin.name)
}

/// The config file `file` (relative to the workspace); `None` when knip's answer is not known here.
pub fn read_file(plugin: &Plugin, workspace: &Workspace, file: &str, production: bool) -> Option<Found> {
    if !is_ported(plugin) {
        return None;
    }
    let config = load::load(&workspace.dir.join(file))?;
    resolve(plugin, workspace, file, &config, false, production)
}

/// The `package.json` value of the plugin's key, already known to be truthy.
pub fn read_manifest(plugin: &Plugin, workspace: &Workspace, config: &Value, production: bool) -> Option<Found> {
    if !is_ported(plugin) {
        return None;
    }
    resolve(plugin, workspace, "package.json", config, true, production)
}

fn resolve(
    plugin: &Plugin,
    workspace: &Workspace,
    file: &str,
    config: &Value,
    manifest: bool,
    production: bool,
) -> Option<Found> {
    if !truthy(config) || (production && plugin.name == "lint-staged") {
        return Some(Found::default());
    }
    let cwd = absolute(workspace.dir);
    let config_file = text_join(&cwd, file);
    let origin =
        ScriptsOrigin { dir: workspace.dir, manifest: workspace.manifest, containing_file: config_file.clone() };
    let options = plugins::Options {
        cwd: &cwd,
        is_manifest: manifest,
        origin,
        entry: &plugin.entry,
        config_file: &config_file,
        production,
    };
    let mut found = Found::default();
    for mut input in plugins::resolve_config(&plugin.name, config, &options)? {
        input["containingFile"] = json!(file);
        if input["type"] == "config" {
            found.configs.push(input);
        } else {
            found.inputs.push(input);
        }
    }
    Some(found)
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        _ => true,
    }
}

/// `typescript-knip-load`: one config file path per stdin line, answered by one line `{"value": ...}` with what knip's
/// `load` returns for it, or `null` where this port does not know.
pub fn load_lines() {
    for line in std::io::stdin().lock().lines() {
        let path = line.unwrap_or_else(|problem| crate::cli::fail(&format!("typescript-knip-load: cannot read stdin: {problem}")));
        let answer = load::load(std::path::Path::new(&path));
        println!("{}", answer.map_or(Value::Null, |value| json!({ "value": value })));
    }
}
