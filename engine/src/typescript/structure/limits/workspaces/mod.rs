//! `nitpicker/no-uncollected-tests`: the packages of a workspace whose tests nothing runs.
mod glob;
mod selection;

use crate::project::by_code_units;
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::patterns::js_regex;
use crate::project::rows::{Ratchet, Row};
use crate::project::{is_js_space, js_trim};
use crate::typescript::runner::Project;
use crate::typescript::runner::manifest::Manifest;
use glob::Glob;
use regex::Regex;
use selection::{Selection, field, texts};
use serde_json::Value;
use std::sync::LazyLock;

const RULE: &str = "nitpicker/no-uncollected-tests";
const KEY: &str = "uncollected-workspace-tests";
const MANIFEST: &str = "package.json";
const PNPM_WORKSPACE: &str = "pnpm-workspace.yaml";
const OUTPUT_FOLDERS: [&str; 4] = ["node_modules", "dist", "build", "coverage"];
const NPM_DEFAULT_TEST: &str = "no test specified";
const FORM: &str = "Add a `test` script to its package.json, or add the package to the root test config's `projects`.";
const REASON: &str = "it has no `test` script and the root test config does not include it";

static TEST_FILE: LazyLock<Regex> = LazyLock::new(|| js_regex(r"\.(?:test|spec)\.(?:[cm]?[jt]s|[jt]sx)$", false));
static PACKAGES: LazyLock<Regex> = LazyLock::new(|| js_regex(r"^packages\s*:", false));
static ITEM: LazyLock<Regex> = LazyLock::new(|| js_regex(r##"^\s*-\s*['"]?([^'"#\s]+)['"]?\s*$"##, false));

fn pnpm_packages(project: &Project) -> Vec<String> {
    let Ok(bytes) = std::fs::read(project.root.join(PNPM_WORKSPACE)) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    let lines = text
        .split(['\n', '\r'])
        .skip_while(|line| !PACKAGES.is_match(line))
        .skip(1);
    let is_indented = |line: &&str| line.chars().next().is_none_or(is_js_space);
    let items = lines.take_while(is_indented).filter_map(|line| ITEM.captures(line));
    items.map(|item| item[1].to_string()).collect()
}

/// The globs of the packages, those that leave packages out apart.
fn globs(project: &Project, manifest: Option<&Manifest>) -> (Vec<Glob>, Vec<Glob>) {
    let declared = field(manifest, &["workspaces"]);
    let declared = declared
        .filter(|value| value.is_array())
        .or_else(|| field(manifest, &["workspaces", "packages"]));
    let (mut included, mut left_out) = (Vec::new(), Vec::new());
    for glob in texts(declared).iter().chain(&pnpm_packages(project)) {
        let (globs, glob) = match glob.strip_prefix('!') {
            Some(glob) => (&mut left_out, glob),
            None => (&mut included, glob.as_str()),
        };
        let glob = glob.strip_prefix("./").unwrap_or(glob);
        globs.push(Glob::new(glob.strip_suffix('/').unwrap_or(glob)));
    }
    (included, left_out)
}

/// The files that no build or installation made.
fn own_files(project: &Project) -> Vec<&str> {
    let is_own = |file: &&str| {
        let mut folders = file.split('/').rev().skip(1);
        !folders.any(|folder| OUTPUT_FOLDERS.contains(&folder))
    };
    project.files.iter().map(String::as_str).filter(is_own).collect()
}

fn packages<'p>(files: &[&'p str], (included, left_out): &(Vec<Glob>, Vec<Glob>)) -> Vec<&'p str> {
    let takes = |globs: &[Glob], folder: &str| globs.iter().any(|glob| glob.is_match(folder));
    let folder = |file: &&'p str| match file.rsplit_once('/') {
        Some((folder, MANIFEST)) => Some(folder),
        _ => None,
    };
    let folders = files.iter().filter_map(folder);
    let mut packages: Vec<&str> = folders
        .filter(|folder| takes(included, folder) && !takes(left_out, folder))
        .collect();
    packages.sort_by(|left, right| by_code_units(left, right));
    packages.dedup();
    packages
}

fn has_test_script(manifest: Option<&Manifest>) -> bool {
    let script = field(manifest, &["scripts", "test"]).and_then(Value::as_str);
    script.is_some_and(|script| !js_trim(script).is_empty() && !script.contains(NPM_DEFAULT_TEST))
}

/// The tests of a package, those in hidden folders left out.
fn tests<'p>(files: &[&'p str], package: &str) -> Vec<&'p str> {
    let is_test = |file: &&&str| {
        let below = file.strip_prefix(package).and_then(|below| below.strip_prefix('/'));
        TEST_FILE.is_match(file) && below.is_some_and(|below| !below.split('/').any(|name| name.starts_with('.')))
    };
    files.iter().filter(is_test).copied().collect()
}

fn finding(manifest: &str, count: usize) -> Row {
    let files = format!("{count} test file{}", if count == 1 { "" } else { "s" });
    let entry = Entry {
        rule: RULE,
        path: manifest,
        ..Entry::default()
    };
    let fix = format!("{FORM} {}", entry.sentence());
    let message = format!("Nothing runs the {files} of this workspace package: {REASON}. {fix}");
    let ratchet = Ratchet {
        key: KEY.to_string(),
        value: count,
        worse_message: format!(
            "The test files of this workspace package that nothing runs grew from {{base}} to {count}: {REASON}. {fix}"
        ),
        worse_allowed_form: Some(FORM.to_string()),
        held_message: format!(
            "Workspace package: {files} that nothing runs, allowed because base had {{base}}; any new one fails."
        ),
        ..Ratchet::default()
    };
    Row::enforceable(RULE, manifest, format!("{KEY}:{count}"), message)
        .allowed_form(FORM)
        .ratchet(ratchet)
}

pub fn rows(project: &Project, exceptions: &Exceptions) -> Result<Vec<Row>, String> {
    let manifest = Manifest::read(&project.root);
    let files = own_files(project);
    let packages = packages(&files, &globs(project, manifest.as_deref()));
    if packages.is_empty() {
        return Ok(Vec::new());
    }
    let selection = Selection::of(project, manifest.as_deref())?;
    let row = |package: &str| {
        if has_test_script(Manifest::read(&project.root.join(package)).as_deref()) {
            return None;
        }
        let tests = tests(&files, package);
        let runs = |selection: &Selection| selection.collects(package, &tests);
        if tests.is_empty() || selection.as_ref().is_some_and(runs) {
            return None;
        }
        let manifest = format!("{package}/{MANIFEST}");
        (!exceptions.excepts(RULE, &[&manifest, package])).then(|| finding(&manifest, tests.len()))
    };
    Ok(packages.into_iter().filter_map(row).collect())
}
