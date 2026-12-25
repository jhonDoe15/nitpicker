//! The part of a knip run that comes from its plugins, for one workspace, so dead-code checks can start from the
//! engine's import graph: which plugins knip enables and the entry and config files they add. knip is ISC licensed;
//! `plugins.json` is generated from its plugins and the logic follows its `WorkspaceWorker`.
pub mod configs;
pub mod dependencies;
mod enable;
pub mod files;
mod follow;
mod glob;
mod inputs;
pub mod installed;
pub mod loaded_folders;
pub mod picomatch;
pub mod report;
mod resolve;
pub mod scripts;
mod table;
pub mod unused_exports;
pub mod unused_files;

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
    let mut arguments = crate::cli::Args::new("typescript-knip-plugins", args);
    let mut dir = None;
    let mut config = Value::Object(Default::default());
    let mut production = false;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--dir" => dir = Some(arguments.value("--dir")),
            "--config" => {
                let file = arguments.value("--config");
                config = serde_json::from_str(&crate::cli::args::read(&file))
                    .unwrap_or_else(|problem| crate::cli::fail(&format!("typescript-knip-plugins: {file} is not JSON: {problem}")));
            }
            "--production" => production = true,
            other => arguments.unknown(other),
        }
    }
    let dir = arguments.required(dir, "--dir");
    println!("{}", workspace_plugins(Path::new(&dir), &config, production));
}

/// What knip's `runPlugins` answers for the workspace `dir` (knip's only workspace): `inputs` is the whole list, in
/// knip's order, from the scripts, every plugin run and the config files they name; `configInputs` are the config
/// inputs that were followed; `plugins` shows each enabled plugin's first run. When `pending` (here or in a plugin)
/// is not empty, the answer is incomplete.
pub fn workspace_plugins(dir: &Path, config: &Value, production: bool) -> Value {
    let text = crate::engine::encoding::read_typescript(dir.join("package.json")).unwrap_or_default();
    let parsed: Option<Value> = serde_json::from_str(&text).ok().filter(Value::is_object);
    let manifest = parsed.clone().unwrap_or(json!({}));
    let workspace = Workspace { dir, manifest: &manifest, dependencies: dependencies_of(&manifest), config };
    let monorepo = manifest.get("workspaces").is_some() || dir.join("pnpm-workspace.yaml").exists();
    let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let mut store = follow::Store::new(scripts::absolute(&real), &manifest, monorepo);
    let scripts = scripts::workspace_scripts(dir, &manifest, production);
    let mut all: Vec<Value> = scripts["inputs"].as_array().cloned().unwrap_or_default();
    for input in scripts["configs"].as_array().into_iter().flatten() {
        let mut input = input.clone();
        input["containingFile"] = json!("package.json");
        store.store(&input);
    }
    let mut names = Vec::new();
    let mut undecided = Vec::new();
    let mut plugins = Vec::new();
    let mut pending = Vec::new();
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
                let files = store.take(&plugin.name);
                let mut seen = store.take_seen(&plugin.name);
                let given = inputs::Given { files, resolved: false, seen: &mut seen };
                let answer = inputs::run_plugin(plugin, &workspace, production, given);
                store.keep_seen(&plugin.name, seen);
                names.push(plugin.name.clone());
                for input in &answer.configs {
                    store.store(input);
                }
                all.extend(answer.inputs.iter().cloned());
                let (name, title) = (&plugin.name, &plugin.title);
                let (inputs, configs, pending) = (answer.inputs, answer.configs, answer.pending);
                plugins.push(
                    json!({ "name": name, "title": title, "inputs": inputs, "configs": configs, "pending": pending }),
                );
            }
        }
    }
    second_pass(&mut store, &workspace, production, &mut all, &mut pending);
    if parsed.is_none() {
        pending.push("package.json unreadable".to_string());
    }
    if !undecided.is_empty() {
        pending.push("undecided plugins".to_string());
    }
    if config.get("workspaces").is_some() {
        pending.push("workspaces".to_string());
    }
    if scripts["pending"].as_array().is_some_and(|names| !names.is_empty()) {
        pending.push("scripts".to_string());
    }
    for reason in store.pending.drain(..) {
        if !pending.contains(&reason) {
            pending.push(reason);
        }
    }
    let mut answer = json!({ "enabled": names, "undecided": undecided, "plugins": plugins, "scripts": scripts });
    answer["inputs"] = json!(all);
    answer["configInputs"] = json!(store.handled);
    answer["pending"] = json!(pending);
    answer
}

/// knip's loop over the config files still stored once every enabled plugin ran.
fn second_pass(
    store: &mut follow::Store,
    workspace: &Workspace,
    production: bool,
    all: &mut Vec<Value>,
    pending: &mut Vec<String>,
) {
    while let Some((name, files)) = store.next() {
        let Some(plugin) = table::plugins().iter().find(|plugin| plugin.name == name) else {
            pending.push(format!("config files for unknown plugin {name}"));
            continue;
        };
        if workspace.config.get(&name) == Some(&Value::Bool(false)) {
            all.extend(files.iter().map(|file| inputs::entry_input(file, false, None)));
            continue;
        }
        let mut seen = store.take_seen(&name);
        let unprocessed: Vec<String> = files.into_iter().filter(|file| !seen.contains(file)).collect();
        if unprocessed.is_empty() {
            store.keep_seen(&name, seen);
            continue;
        }
        let given = inputs::Given { files: unprocessed, resolved: true, seen: &mut seen };
        let answer = inputs::run_plugin(plugin, workspace, production, given);
        store.keep_seen(&name, seen);
        for input in &answer.configs {
            store.store(input);
        }
        all.extend(answer.inputs);
        pending.extend(answer.pending.into_iter().map(|reason| format!("{name}: {reason}")));
    }
}
