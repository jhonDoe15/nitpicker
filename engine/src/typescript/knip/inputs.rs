//! What `runPlugin` of knip's `WorkspaceWorker` adds for one enabled plugin, as far as it follows from files and the
//! manifest alone: the config files found, the plugin's own entry and production patterns when it takes them, and the
//! `resolve` answers of the plugins ported here. Whatever needs a config file loaded or read, or the scripts parsed,
//! is named in `pending` instead.
use super::configs;
use super::enable::{Workspace, runs_node_tests, truthy};
use super::glob::find_files;
use super::table::{FUNCTION, Plugin};
use serde_json::{Value, json};

/// Starts the reason that waits for the value of a config file.
pub const VALUE_OF: &str = "value of ";

pub struct Override {
    pub config: Option<Vec<String>>,
    pub entry: Option<Vec<String>>,
}

/// `normalizePluginConfig` of knip for a plugin key of the knip config; `None` for `true` and `false`.
pub fn override_of(value: &Value) -> Option<Override> {
    match value {
        Value::Bool(_) | Value::Null => None,
        Value::Object(fields) => Some(Override {
            config: fields.get("config").map(arrayify),
            entry: fields.get("entry").map(arrayify),
        }),
        other => Some(Override {
            config: truthy(Some(other)).then(|| arrayify(other)),
            entry: None,
        }),
    }
}

fn arrayify(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items.iter().map(text_of).collect(),
        Value::Null => Vec::new(),
        other => vec![text_of(other)],
    }
}

fn text_of(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_string)
}

pub struct Answer {
    pub inputs: Vec<Value>,
    pub configs: Vec<Value>,
    pub pending: Vec<String>,
}

/// One `runPlugin` call: with `given` empty, the plugin's config patterns; otherwise also the config files stored
/// for it (workspace-relative), alone when `resolved` (knip's second pass). `seen` holds the plugin's config files
/// already read.
pub fn run_plugin(plugin: &Plugin, workspace: &Workspace, production: bool, given: Given) -> Answer {
    let mut answer = Answer {
        inputs: Vec::new(),
        configs: Vec::new(),
        pending: Vec::new(),
    };
    let overridden = workspace.config.get(&plugin.name).and_then(override_of);
    let mut patterns = Vec::new();
    if !given.resolved {
        let own = overridden
            .as_ref()
            .and_then(|value| value.config.clone())
            .unwrap_or_else(|| plugin.config.clone());
        patterns.extend(own.into_iter().filter(|pattern| !pattern.is_empty()));
    }
    if patterns.iter().any(|pattern| pattern == FUNCTION) {
        answer.pending.push("config patterns from a function".to_string());
        return answer;
    }
    if given.files.iter().any(|file| file.contains(GLOB_CHARACTERS)) {
        answer
            .pending
            .push("stored config file with glob characters".to_string());
        return answer;
    }
    patterns.extend(given.files.iter().cloned());
    let Some(files) = find_files(workspace.dir, &patterns) else {
        answer.pending.push("config patterns this glob cannot read".to_string());
        return answer;
    };
    let seen = given.seen;
    if given.resolved {
        seen.extend(given.files.iter().filter(|file| !files.contains(file)).cloned());
    }
    let reads_config = plugin.resolve_config || plugin.resolve_from_ast;
    if let Some(entry) = overridden.as_ref().and_then(|value| value.entry.as_ref()) {
        let as_production = production && !plugin.production.is_empty();
        answer
            .inputs
            .extend(entry.iter().map(|id| entry_input(id, as_production, None)));
    } else if !reads_config || files.iter().all(|file| is_manifest(file)) {
        answer
            .inputs
            .extend(plugin.entry.iter().map(|id| entry_input(id, false, None)));
        answer
            .inputs
            .extend(plugin.production.iter().map(|id| entry_input(id, true, None)));
    }
    for file in &files {
        if !seen.insert(file.clone()) {
            continue;
        }
        if is_manifest(file) {
            manifest_config(plugin, workspace, production, &mut answer);
            continue;
        }
        if reads_config {
            match configs::read_file(plugin, workspace, file, production) {
                Some(found) => answer.add(found),
                None if configs::needs_value(plugin, workspace, file) => {
                    answer.pending.push(format!("{VALUE_OF}{file}"))
                }
                None => answer.pending.push(format!("config file {file}")),
            }
        }
        answer.inputs.push(entry_input(file, false, None));
    }
    if plugin.resolve {
        resolve(plugin, workspace, &mut answer);
    }
    if answer
        .inputs
        .iter()
        .any(|input| input["specifier"].as_str().is_some_and(|id| id.starts_with('!')))
    {
        for input in &mut answer.inputs {
            input["group"] = json!(plugin.name);
        }
    }
    answer
}

/// Characters a stored config file path may not hold: knip globs the path, so they would not read literally.
const GLOB_CHARACTERS: [char; 12] = ['*', '?', '[', ']', '{', '}', '(', ')', '!', '+', '@', '\\'];

pub struct Given<'a> {
    pub files: Vec<String>,
    pub resolved: bool,
    pub seen: &'a mut std::collections::BTreeSet<String>,
}

fn is_manifest(file: &str) -> bool {
    file.rsplit('/').next() == Some("package.json")
}

pub fn entry_input(specifier: &str, production: bool, containing: Option<&str>) -> Value {
    let mut input = json!({ "type": "entry", "specifier": specifier });
    if production {
        input["production"] = json!(true);
    }
    if let Some(file) = containing {
        input["containingFile"] = json!(file);
    }
    input
}

impl Answer {
    fn add(&mut self, found: configs::Found) {
        self.inputs.extend(found.inputs);
        self.configs.extend(found.configs);
    }
}

fn manifest_config(plugin: &Plugin, workspace: &Workspace, production: bool, answer: &mut Answer) {
    if !plugin.resolve_config {
        return;
    }
    let key = plugin.package_json_path.as_deref().unwrap_or(&plugin.name);
    let value = match key {
        FUNCTION if plugin.name == "tsx" => Some(workspace.manifest),
        FUNCTION => {
            answer
                .pending
                .push("package.json config read by a function".to_string());
            return;
        }
        key => key
            .split('.')
            .try_fold(workspace.manifest, |value, part| value.get(part)),
    };
    if truthy(value) {
        match value.and_then(|config| configs::read_manifest(plugin, workspace, config, production)) {
            Some(found) => answer.add(found),
            None => answer.pending.push(format!("package.json#{key}")),
        }
    }
}

/// `patterns` of the node plugin.
const NODE_TESTS: [&str; 4] = [
    "**/*{.,-,_}test.{cjs,mjs,js,cts,mts,ts}",
    "**/test-*.{cjs,mjs,js,cts,mts,ts}",
    "**/test.{cjs,mjs,js,cts,mts,ts}",
    "**/test/**/*.{cjs,mjs,js,cts,mts,ts}",
];

fn resolve(plugin: &Plugin, workspace: &Workspace, answer: &mut Answer) {
    match plugin.name.as_str() {
        "node" => {
            let Some(runs_tests) = runs_node_tests(workspace.manifest) else {
                return answer.pending.push("resolve".to_string());
            };
            let from_manifest = |id: &str, production: bool| entry_input(id, production, Some("package.json"));
            answer
                .inputs
                .extend(plugin.entry.iter().map(|id| from_manifest(id, true)));
            if runs_tests {
                answer.inputs.extend(NODE_TESTS.map(|id| from_manifest(id, false)));
            }
        }
        "size-limit" => {
            let names = ["dependencies", "devDependencies"]
                .iter()
                .filter_map(|field| workspace.manifest.get(field));
            let names = names.filter_map(Value::as_object).flat_map(|names| names.keys());
            for name in names.filter(|name| name.starts_with("@size-limit/")) {
                let input = json!({ "type": "dependency", "specifier": name, "containingFile": "package.json" });
                answer.inputs.push(input);
            }
        }
        "vite" if !super::enable::is_file(workspace.dir, "index.html") => {}
        _ => answer.pending.push("resolve".to_string()),
    }
}
