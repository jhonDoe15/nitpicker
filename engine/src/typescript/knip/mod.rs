//! The part of a knip run that comes from its plugins, for one workspace, so dead-code checks can start from the
//! engine's import graph: which plugins knip enables and the entry and config files they add. knip is ISC licensed;
//! `plugins.json` is generated from its plugins and the logic follows its `WorkspaceWorker`.
mod configs;
mod enable;
mod glob;
mod inputs;
pub mod scripts;
mod table;

#[cfg(test)]
mod tests;

use enable::{Enabled, Workspace, dependencies_of, enabled};
use serde_json::{Value, json};
use std::path::Path;

/// `typescript-knip-plugins --dir <workspace> [--config <knip config JSON file>] [--production]`: one JSON object
/// with `enabled` (plugin names in knip's order), `undecided` (plugins whose check needs the scripts parsed),
/// `plugins` (per enabled plugin its `inputs` and what is still `pending`), `scripts` (what the manifest scripts add)
/// and the workspace-wide `pending`.
pub fn run(args: &[String]) {
    let mut dir = None;
    let mut config = Value::Object(Default::default());
    let mut production = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--dir" => {
                index += 1;
                dir = args.get(index).cloned();
            }
            "--config" => {
                index += 1;
                let text = std::fs::read_to_string(args.get(index).expect("--config file")).expect("read --config");
                config = serde_json::from_str(&text).expect("--config JSON");
            }
            "--production" => production = true,
            other => panic!("unknown argument {other}"),
        }
        index += 1;
    }
    let dir = dir.expect("--dir");
    println!("{}", workspace_plugins(Path::new(&dir), &config, production));
}

pub fn workspace_plugins(dir: &Path, config: &Value, production: bool) -> Value {
    let text = std::fs::read_to_string(dir.join("package.json")).unwrap_or_default();
    let parsed: Option<Value> = serde_json::from_str(&text).ok().filter(Value::is_object);
    let manifest = parsed.clone().unwrap_or(json!({}));
    let workspace = Workspace { dir, manifest: &manifest, dependencies: dependencies_of(&manifest), config };
    let mut names = Vec::new();
    let mut undecided = Vec::new();
    let mut plugins = Vec::new();
    let mut config_files = false;
    for plugin in table::plugins() {
        let setting = config.get(&plugin.name);
        if setting == Some(&Value::Bool(false)) {
            continue;
        }
        let state = if enable::is_set(setting) { Enabled::Yes } else { enabled(plugin, &workspace) };
        match state {
            Enabled::No => continue,
            Enabled::Undecided => undecided.push(plugin.name.clone()),
            Enabled::Yes => {
                let answer = inputs::run_plugin(plugin, &workspace, production);
                names.push(plugin.name.clone());
                let (name, title) = (&plugin.name, &plugin.title);
                let (inputs, configs, pending) = (answer.inputs, answer.configs, answer.pending);
                let has_configs = !configs.is_empty();
                let plugin = json!({ "name": name, "title": title, "inputs": inputs, "configs": configs, "pending": pending });
                plugins.push(plugin);
                config_files |= has_configs;
            }
        }
    }
    let mut pending = Vec::new();
    if parsed.is_none() {
        pending.push("package.json unreadable");
    }
    if !undecided.is_empty() {
        pending.push("undecided plugins");
    }
    if config.get("workspaces").is_some() {
        pending.push("workspaces");
    }
    let scripts = scripts::workspace_scripts(dir, &manifest, production);
    if scripts["pending"].as_array().is_some_and(|names| !names.is_empty()) {
        pending.push("scripts");
    }
    if scripts["configs"].as_array().is_some_and(|configs| !configs.is_empty()) {
        pending.push("config files from scripts");
    }
    if config_files {
        pending.push("config files from configs");
    }
    json!({ "enabled": names, "undecided": undecided, "plugins": plugins, "scripts": scripts, "pending": pending })
}
