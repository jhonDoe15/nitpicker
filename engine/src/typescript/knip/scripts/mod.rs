//! The inputs knip takes from a workspace's `package.json` scripts (`getInputsFromScripts` and the manifest part of
//! `WorkspaceWorker.runPlugins`): binaries, entries, dependencies and plugin config files named on command lines.
//! A script this port cannot read exactly is named in `pending` and left to knip.
mod command;
mod hooks;
mod plugin_args;
mod runners;
mod table;
mod text;

#[cfg(test)]
mod syntax_tests;
#[cfg(test)]
mod tests;

use command::{Context, dependencies_from_script};
pub use command::{Inputs, extract_binary};
use serde_json::{Value, json};
use std::path::Path;

/// What the manifest scripts add: `inputs` (with `containingFile`), `configs` (plugin config files to read next)
/// and the names of the scripts in `pending`.
pub fn workspace_scripts(dir: &Path, manifest: &Value, production: bool) -> Value {
    let Some(scripts) = manifest.get("scripts") else {
        return json!({ "inputs": [], "configs": [], "pending": [] });
    };
    let Some(scripts) = scripts.as_object() else {
        return json!({ "inputs": [], "configs": [], "pending": ["<scripts>"] });
    };
    let context = context(dir, manifest);
    let mut pending = Vec::new();
    let mut development = Vec::new();
    let mut start = Vec::new();
    for (name, script) in js_order(scripts)
        .into_iter()
        .filter(|(name, _)| name.chars().next().is_some_and(is_word_char))
    {
        if name == "__proto__" {
            pending.push(name.clone());
            continue;
        }
        match script_inputs(script, &context) {
            Some(inputs) if name == "start" => start.extend(inputs),
            Some(inputs) => development.extend(inputs),
            None => pending.push(name.clone()),
        }
    }
    let mut inputs = Vec::new();
    let mut configs = Vec::new();
    for input in development.iter().chain(&start) {
        let input = input.clone();
        match input["type"].as_str() {
            Some("config") => configs.push(input),
            Some("catalog") => inputs.push(input),
            _ if !production || input["production"] == true || is_in(&start, &input) => inputs.push(input),
            _ => {}
        }
    }
    for input in &mut inputs {
        input["containingFile"] = json!("package.json");
    }
    json!({ "inputs": inputs, "configs": configs, "pending": pending })
}

/// The order of `Object.values`: array-index keys first, ascending, then the others as written.
fn js_order(scripts: &serde_json::Map<String, Value>) -> Vec<(&String, &Value)> {
    let index = |name: &str| {
        let canonical = name == "0" || (!name.starts_with('0') && name.chars().all(|c| c.is_ascii_digit()));
        name.parse::<u64>()
            .ok()
            .filter(|&value| canonical && value < u64::from(u32::MAX))
    };
    let mut indexed: Vec<(u64, (&String, &Value))> = scripts
        .iter()
        .filter_map(|entry| index(entry.0).map(|value| (value, entry)))
        .collect();
    indexed.sort_by_key(|(value, _)| *value);
    let rest = scripts.iter().filter(|(name, _)| index(name).is_none());
    indexed.into_iter().map(|(_, entry)| entry).chain(rest).collect()
}

fn is_in(inputs: &[Value], input: &Value) -> bool {
    inputs
        .iter()
        .any(|other| other["specifier"] == input["specifier"] && other["type"] == input["type"])
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn context<'a>(dir: &Path, manifest: &'a Value) -> Context<'a> {
    let cwd = absolute(dir);
    let containing_file = text::js::join(&cwd, "package.json");
    let monorepo = manifest.get("workspaces").is_some() || dir.join("pnpm-workspace.yaml").exists();
    Context {
        cwd,
        containing_file,
        manifest,
        known_bins_only: false,
        expanded: None,
        monorepo,
    }
}

/// The workspace directory as knip holds it: absolute, normalized, without a trailing slash.
pub fn absolute(dir: &Path) -> String {
    let cwd = std::path::absolute(dir)
        .unwrap_or_else(|_| dir.to_path_buf())
        .to_string_lossy()
        .to_string();
    let cwd = text::js::join(&cwd, "");
    if cwd.len() > 1 {
        cwd.trim_end_matches('/').to_string()
    } else {
        cwd
    }
}

pub use text::js::join as text_join;

/// `getScriptCommands`: the commands of a script with their arguments, those that another command starts included.
pub fn commands_of(script: &str) -> Option<Vec<(String, Vec<String>)>> {
    let mut found = Vec::new();
    for command in text::grammar::parse(script)?.commands {
        let Some(name) = command.name.filter(|name| !name.value.is_empty()) else {
            continue;
        };
        let binary = command::extract_binary(&name.value);
        if ["c8", "cross-env", "retry-cli"].contains(&binary.as_str()) {
            let words = command.suffix.iter().map(|word| word.text.as_str());
            let rest: Vec<&str> = words.filter(|word| *word != "--").collect();
            found.extend(commands_of(&rest.join(" "))?);
        } else {
            found.push((binary, command.suffix.into_iter().map(|word| word.value).collect()));
        }
    }
    Some(found)
}

/// Where scripts found in a config file run: the workspace and the config file that names them.
pub struct ScriptsOrigin<'a> {
    pub dir: &'a Path,
    pub manifest: &'a Value,
    pub containing_file: String,
}

/// `getInputsFromScripts` of a plugin's `resolveConfig` options, for scripts read from a config file.
pub fn inputs_from_scripts(scripts: &[Value], origin: &ScriptsOrigin) -> Option<Inputs> {
    origin_inputs(scripts, origin, false)
}

/// The same with `knownBinsOnly`: commands that are no plugin binary and no relative path add nothing.
pub fn inputs_from_known_bins(scripts: &[Value], origin: &ScriptsOrigin) -> Option<Inputs> {
    origin_inputs(scripts, origin, true)
}

fn origin_inputs(scripts: &[Value], origin: &ScriptsOrigin, known_bins_only: bool) -> Option<Inputs> {
    let mut context = context(origin.dir, origin.manifest);
    context.containing_file.clone_from(&origin.containing_file);
    context.known_bins_only = known_bins_only;
    let lists: Option<Vec<Inputs>> = scripts.iter().map(|script| script_inputs(script, &context)).collect();
    lists.map(|lists| lists.concat())
}

/// `_getInputsFromScripts` for one script value; `None` when knip's answer is not known here.
fn script_inputs(script: &Value, context: &Context) -> Option<Inputs> {
    let script = match script {
        Value::String(text) => text.as_str(),
        Value::Null | Value::Bool(false) => "",
        _ => return None,
    };
    let inputs = dependencies_from_script(script, context)?;
    Some(inputs.into_iter().filter(kept).collect())
}

fn kept(input: &Value) -> bool {
    let Some(specifier) = input["specifier"].as_str().filter(|specifier| !specifier.is_empty()) else {
        return false;
    };
    if specifier.contains("$__knip__") {
        return false;
    }
    match input["type"].as_str() {
        Some("dependency") => !specifier.starts_with("http"),
        Some("binary") => specifier.chars().next().is_some_and(is_word_char),
        _ => true,
    }
}
