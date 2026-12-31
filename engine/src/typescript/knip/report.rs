//! knip's whole report of one workspace, for one or more knip configs: the unused files, the export issues and the
//! dependency issues. Every file is read once. A run needs knip as soon as one part of one config does, so the first
//! part that goes back sends the whole request back.
use super::inputs::VALUE_OF;
use super::unused_files::{Analysed, Hand, Workspace, analysed, hand, unused};
use super::{dependencies, table, unused_exports};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

#[cfg(test)]
mod tests;

/// The knip config keys, plugins apart, that the parts of the report read or that change no issue.
const GLOBS: [&str; 4] = ["entry", "project", "ignore", "ignoreFiles"];
const LISTS: [&str; 3] = ["ignoreDependencies", "ignoreBinaries", "ignoreUnresolved"];
const FLAGS: [&str; 3] = [
    "includeEntryExports",
    "treatConfigHintsAsErrors",
    "treatTagHintsAsErrors",
];

/// The issue types that make knip read exports at all (`isReportExports`), but for those that are off by default.
const EXPORT_RULES: [&str; 5] = ["exports", "types", "enumMembers", "namespaceMembers", "duplicates"];

/// `typescript-knip-report --dir <workspace> --config <knip config JSON file>...`: one JSON object,
/// `{"reports": [{"issues": [rows]}], "handBack": null}` with a report per config as knip's JSON reporter writes it,
/// but without the empty lists and sorted by file, or `{"handBack": [reasons]}` when knip has to answer. `--values <file>` gives the
/// values of config files that are code; an answer that only waits for some of them lists them as `configs`.
///
/// `--loaded <file>` holds `[{"by": <file>, "entries": [globs]}]`: the files that code loads by a name it puts together
/// at run time. Those of a loader that is used become entries of the one config, until no further loader is; the
/// answer names the loaders in `loaded`.
pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("typescript-knip-report", args);
    let mut dir = None;
    let mut configs = Vec::new();
    let mut values = json!({});
    let mut loaded = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--dir" => dir = Some(arguments.value("--dir")),
            "--config" => configs.push(read_json(&arguments.value("--config"))),
            "--values" => values = read_json(&arguments.value("--values")),
            "--loaded" => loaded = Some(read_json(&arguments.value("--loaded"))),
            other => arguments.unknown(other),
        }
    }
    let dir = arguments.required(dir, "--dir");
    let root = Path::new(&dir)
        .canonicalize()
        .unwrap_or_else(|problem| crate::cli::fail(&format!("typescript-knip-report: cannot read {dir}: {problem}")));
    // knip runs in the workspace, and an empty `baseUrl` stands for the working folder.
    if let Err(problem) = std::env::set_current_dir(&root) {
        crate::cli::fail(&format!("typescript-knip-report: cannot work in {dir}: {problem}"));
    }
    let answer = match (&loaded, configs.as_slice()) {
        (None, _) => reports(&root, &configs, &values),
        (Some(loaded), [config]) => with_loaded(&root, config, &values, loaded),
        (Some(_), _) => crate::cli::fail("typescript-knip-report: --loaded goes with one --config"),
    };
    println!("{answer}");
}

fn read_json(file: &str) -> Value {
    serde_json::from_str(&crate::cli::args::read(file))
        .unwrap_or_else(|problem| crate::cli::fail(&format!("typescript-knip-report: {file} is not JSON: {problem}")))
}

/// knip's reports for the workspace `dir` (knip's only workspace), one per config, or the reasons it cannot say.
pub fn reports(dir: &Path, configs: &[Value], values: &Value) -> Value {
    let found: Result<Vec<Value>, Hand> = configs.iter().map(|config| report(dir, config, values)).collect();
    match found {
        Ok(reports) => json!({ "reports": reports, "handBack": null }),
        Err(reasons) => handed_back(&reasons),
    }
}

fn handed_back(reasons: &Hand) -> Value {
    let waiting: Option<Vec<&str>> = reasons.iter().map(|reason| reason.strip_prefix(VALUE_OF)).collect();
    match waiting {
        Some(files) => json!({ "handBack": reasons, "configs": files }),
        None => json!({ "handBack": reasons }),
    }
}

/// The report of `config` with the files that its used loaders load as entries.
pub fn with_loaded(dir: &Path, config: &Value, values: &Value, loaders: &Value) -> Value {
    last_round(dir, config, values, loaders).unwrap_or_else(|reasons| handed_back(&reasons))
}

/// Only the unused files say which loaders are used, so the other issues are collected once, in the round after which
/// no further loader is used.
fn last_round(dir: &Path, config: &Value, values: &Value, loaders: &Value) -> Result<Value, Hand> {
    readable(config)?;
    other_issues(dir)?;
    let workspace = Workspace::read(dir, config, values)?;
    let mut used: Vec<&Value> = Vec::new();
    loop {
        let config = with_entries(config, &used);
        readable(&config)?;
        let analysed = workspace.analysed(&config)?;
        let files = unused(&analysed, &config);
        let next = files
            .as_ref()
            .map_or_else(|_| Vec::new(), |files| used_loaders(files, loaders));
        if next.len() <= used.len() {
            let found = issues(dir, &config, &analysed, files)?;
            let names: Vec<&Value> = used.iter().map(|loader| &loader["by"]).collect();
            return Ok(json!({ "reports": [found], "loaded": names, "handBack": null }));
        }
        used = next;
    }
}

fn with_entries(config: &Value, loaders: &[&Value]) -> Value {
    let mut config = config.clone();
    let mut entries = config["entry"].as_array().cloned().unwrap_or_default();
    for entry in loaders
        .iter()
        .filter_map(|loader| loader["entries"].as_array())
        .flatten()
    {
        if !entries.contains(entry) {
            entries.push(entry.clone());
        }
    }
    if !loaders.is_empty() {
        config["entry"] = json!(entries);
    }
    config
}

/// The loaders that are not among the unused files.
fn used_loaders<'l>(unused: &[String], loaders: &'l Value) -> Vec<&'l Value> {
    let unused: HashSet<&str> = unused.iter().map(String::as_str).collect();
    let all = loaders.as_array().into_iter().flatten();
    all.filter(|loader| !loader["by"].as_str().is_some_and(|by| unused.contains(by)))
        .collect()
}

fn report(dir: &Path, config: &Value, values: &Value) -> Result<Value, Hand> {
    readable(config)?;
    other_issues(dir)?;
    let analysed = analysed(dir, config, values)?;
    issues(dir, config, &analysed, unused(&analysed, config))
}

/// The rows of the unused files, the export issues and the dependency issues.
fn issues(dir: &Path, config: &Value, analysed: &Analysed, files: Result<Vec<String>, Hand>) -> Result<Value, Hand> {
    let mut rows: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    let exports = unused_exports::issues_in(analysed, config);
    let dependencies = dependencies::issues_in(dir, analysed, config);
    let (files, exports, dependencies) = match (files, exports, dependencies) {
        (Ok(files), Ok(exports), Ok(dependencies)) => (files, exports, dependencies),
        (files, exports, dependencies) => {
            let reasons = [files.err(), exports.err(), dependencies.err()];
            return Err(reasons.into_iter().flatten().flatten().collect());
        }
    };
    for file in files {
        let name = json!([{ "name": file }]);
        rows.entry(file).or_default().insert("files".to_string(), name);
    }
    for row in exports.into_iter().chain(dependencies) {
        let Value::Object(row) = row else { continue };
        let file = row.get("file").and_then(Value::as_str).unwrap_or_default().to_string();
        let lists = row
            .into_iter()
            .filter(|(_, list)| list.as_array().is_some_and(|items| !items.is_empty()));
        rows.entry(file).or_default().extend(lists);
    }
    let issues: Vec<Value> = rows
        .into_iter()
        .map(|(file, mut row)| {
            row.insert("file".to_string(), json!(file));
            Value::Object(row)
        })
        .collect();
    Ok(json!({ "issues": issues }))
}

/// Whether every setting of the config is one that this port reads, in the shape that knip's schema takes.
fn readable(config: &Value) -> Result<(), Hand> {
    let Some(settings) = config.as_object() else {
        return hand("a config that is no object");
    };
    for (key, value) in settings {
        let is_known = match key.as_str() {
            "$schema" => value.is_string(),
            "rules" => value.as_object().is_some_and(|rules| rules.values().all(is_severity)),
            key if GLOBS.contains(&key) => is_texts(value),
            key if LISTS.contains(&key) => value.is_array() && is_texts(value),
            "ignoreWorkspaces" => is_folders(value),
            key if FLAGS.contains(&key) => value.is_boolean(),
            key if table::plugins().iter().any(|plugin| plugin.name == key) => is_plugin(value),
            _ => false,
        };
        if !is_known {
            return hand(format!("config {key}"));
        }
    }
    if EXPORT_RULES.iter().all(|rule| config["rules"][*rule] == "off") {
        return hand("config rules without exports");
    }
    Ok(())
}

fn is_severity(value: &Value) -> bool {
    ["error", "warn", "off"].iter().any(|severity| value == severity)
}

fn is_texts(value: &Value) -> bool {
    value.is_string() || value.as_array().is_some_and(|items| items.iter().all(Value::is_string))
}

/// The folders of packages to leave out; a negated one would bring a package back.
fn is_folders(value: &Value) -> bool {
    let is_folder = |item: &Value| item.as_str().is_some_and(|folder| !folder.starts_with('!'));
    value.as_array().is_some_and(|items| items.iter().all(is_folder))
}

fn is_plugin(value: &Value) -> bool {
    let is_setting =
        |(key, value): (&String, &Value)| ["config", "entry", "project"].contains(&key.as_str()) && is_texts(value);
    value.is_boolean()
        || is_texts(value)
        || value
            .as_object()
            .is_some_and(|settings| settings.iter().all(is_setting))
}

/// What knip reports besides the three parts: the catalogs of a package manager, the owners of each file, and the
/// settings under `knip` in the manifest.
fn other_issues(dir: &Path) -> Result<(), Hand> {
    let read = |file: &str| crate::engine::encoding::read_typescript(dir.join(file)).unwrap_or_default();
    let text = read("package.json");
    let manifest: Value = serde_json::from_str(&text).unwrap_or_default();
    let has_catalogs = manifest.get("catalog").is_some() || manifest.get("catalogs").is_some();
    if has_catalogs || text.contains("\"catalog:") || read(".yarnrc.yml").contains("catalog") {
        return hand("catalogs");
    }
    if manifest["bin"]
        .as_object()
        .is_some_and(|bin| !bin.values().all(Value::is_string))
    {
        return hand("bin of the manifest names no file");
    }
    if manifest.get("knip").is_some() {
        return hand("knip in the manifest");
    }
    if dir.join(".github/CODEOWNERS").exists() {
        return hand("code owners");
    }
    Ok(())
}
