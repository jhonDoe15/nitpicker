//! Which plugins knip enables in a workspace: `isEnabled` of each plugin, ported. A check that needs the scripts
//! parsed (Bun's `bun test`), a gitignore-aware glob (Travis) or a scan for generated type files (vue-router)
//! answers `Undecided` when it could be on.
use super::table::{Enabler, Plugin};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, PartialEq)]
pub enum Enabled {
    Yes,
    No,
    Undecided,
}

pub struct Workspace<'a> {
    pub dir: &'a Path,
    pub manifest: &'a Value,
    pub dependencies: BTreeSet<String>,
    pub config: &'a Value,
    /// The values of the config files that are code, by path from the workspace.
    pub values: &'a Value,
}

pub fn dependencies_of(manifest: &Value) -> BTreeSet<String> {
    ["dependencies", "devDependencies"]
        .iter()
        .filter_map(|field| manifest.get(field).and_then(Value::as_object))
        .flat_map(|names| names.keys().cloned())
        .collect()
}

pub fn enabled(plugin: &Plugin, workspace: &Workspace) -> Enabled {
    let yes = |value: bool| if value { Enabled::Yes } else { Enabled::No };
    let dir = workspace.dir;
    let manifest = workspace.manifest;
    match plugin.enable.as_str() {
        "never" => Enabled::No,
        "dependencies" => yes(has_dependency(&workspace.dependencies, &plugin.enablers)),
        "node" => Enabled::Yes,
        "eslint" => {
            yes(has_dependency(&workspace.dependencies, &plugin.enablers) || name_matches(manifest, is_eslint_config))
        }
        "jest" => yes(has_dependency(&workspace.dependencies, &plugin.enablers)
            || name_matches(manifest, |name| name.starts_with("jest-presets"))),
        "openclaw" => yes(manifest.get("openclaw").is_some()),
        "pnpm" => yes(package_manager_is(manifest, "pnpm@")
            || is_file(dir, "pnpm-lock.yaml")
            || is_file(dir, "pnpm-workspace.yaml")),
        "yarn" => yes(package_manager_is(manifest, "yarn@") || is_file(dir, "yarn.lock")),
        "travis" if is_file(dir, ".travis.yml") => Enabled::Undecided,
        "travis" => Enabled::No,
        "github-actions" => yes(has_workflow_file(dir)),
        "taskfile" => {
            yes(is_set(workspace.config.get("taskfile")) || plugin.config.iter().any(|file| is_file(dir, file)))
        }
        "bun" => bun(dir, manifest),
        "unplugin-vue-router" => vue_router(workspace),
        _ => Enabled::Undecided,
    }
}

fn has_dependency(dependencies: &BTreeSet<String>, enablers: &[Enabler]) -> bool {
    enablers.iter().any(|enabler| match enabler {
        Enabler::Name(name) => dependencies.contains(name),
        Enabler::Pattern { regex, flags } => {
            let source = if flags.contains('i') {
                format!("(?i){regex}")
            } else {
                regex.clone()
            };
            regex::Regex::new(&source).is_ok_and(|pattern| dependencies.iter().any(|name| pattern.is_match(name)))
        }
    })
}

fn is_eslint_config(name: &str) -> bool {
    name.starts_with("eslint-config") || name.contains("/eslint-config")
}

fn name_matches(manifest: &Value, test: impl Fn(&str) -> bool) -> bool {
    manifest
        .get("name")
        .and_then(Value::as_str)
        .is_some_and(|name| !name.is_empty() && test(name))
}

fn package_manager_is(manifest: &Value, prefix: &str) -> bool {
    manifest
        .get("packageManager")
        .and_then(Value::as_str)
        .is_some_and(|value| value.starts_with(prefix))
}

pub fn is_file(dir: &Path, name: &str) -> bool {
    std::fs::metadata(dir.join(name)).is_ok_and(|meta| meta.is_file())
}

/// A plugin key of the knip config that knip reads as on: anything but `false`, since its normalized form is an object.
pub fn is_set(value: Option<&Value>) -> bool {
    value.is_some_and(|value| value != &Value::Bool(false))
}

pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|value| value != 0.0 && !value.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

fn has_workflow_file(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir.join(".github/workflows")) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_string();
        let extension = name.rfind('.').filter(|&dot| dot > 0).map(|dot| &name[dot..]);
        matches!(extension, Some(".yml" | ".yaml"))
    })
}

fn bun(dir: &Path, manifest: &Value) -> Enabled {
    if is_file(dir, "bun.lock") || is_file(dir, "bun.lockb") {
        return Enabled::Yes;
    }
    if scripts_mention(manifest, "bun") {
        Enabled::Undecided
    } else {
        Enabled::No
    }
}

pub fn scripts_mention(manifest: &Value, text: &str) -> bool {
    let scripts = manifest
        .get("scripts")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|scripts| scripts.values());
    scripts.filter_map(Value::as_str).any(|script| script.contains(text))
}

/// `hasNodeTest` of the node plugin; `None` when a script cannot be read.
pub fn runs_node_tests(manifest: &Value) -> Option<bool> {
    let scripts = manifest.get("scripts").and_then(Value::as_object);
    let texts = scripts
        .into_iter()
        .flat_map(|scripts| scripts.values())
        .filter_map(Value::as_str);
    let mut answer = Some(false);
    for script in texts.filter(|script| script.contains("--test")) {
        match super::scripts::commands_of(script) {
            Some(commands) => {
                let is_test = |(binary, args): &(String, Vec<String>)| {
                    (binary == "node" || binary == "nub") && args.iter().any(|arg| arg == "--test")
                };
                if commands.iter().any(is_test) {
                    return Some(true);
                }
            }
            None => answer = None,
        }
    }
    answer
}

fn vue_router(workspace: &Workspace) -> Enabled {
    let dependencies = &workspace.dependencies;
    if dependencies.contains("unplugin-vue-router") {
        return Enabled::Yes;
    }
    if !dependencies.contains("vue-router") {
        return Enabled::No;
    }
    Enabled::Undecided
}
