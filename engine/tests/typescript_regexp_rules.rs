//! Runs the engine's ports of the eslint-plugin-regexp rules on fixtures and compares the findings with what the
//! plugin reported for the same files. Each expected file comes from
//! `parity/regexp-lint-expected.mts <list> <out> <the rules> [globals]` run on the fixtures; a file the plugin throws
//! on is one where the engine hands its regexp rules back with a `_HandBack` row.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: [&str; 29] = [
    "regexp/confusing-quantifier",
    "regexp/no-contradiction-with-assertion",
    "regexp/no-dupe-characters-character-class",
    "regexp/no-empty-alternative",
    "regexp/no-empty-capturing-group",
    "regexp/no-empty-group",
    "regexp/no-empty-lookarounds-assertion",
    "regexp/no-escape-backspace",
    "regexp/no-extra-lookaround-assertions",
    "regexp/no-misleading-capturing-group",
    "regexp/no-obscure-range",
    "regexp/no-optional-assertion",
    "regexp/no-potentially-useless-backreference",
    "regexp/no-trivially-nested-assertion",
    "regexp/no-trivially-nested-quantifier",
    "regexp/no-useless-assertions",
    "regexp/no-useless-backreference",
    "regexp/no-useless-character-class",
    "regexp/no-useless-lazy",
    "regexp/no-useless-quantifier",
    "regexp/no-useless-range",
    "regexp/no-useless-set-operand",
    "regexp/no-useless-string-literal",
    "regexp/no-useless-two-nums-quantifier",
    "regexp/no-zero-quantifier",
    "regexp/optimal-lookaround-quantifier",
    "regexp/optimal-quantifier-concatenation",
    "regexp/prefer-predefined-assertion",
    "regexp/simplify-set-operations",
];

const FILES: [&str; 6] = [
    "crlf.js",
    "handback.js",
    "patterns.js",
    "sets.js",
    "sources.js",
    "typed.ts",
];

const ANALYSIS: [&str; 5] = [
    "assertions.js",
    "classes.js",
    "endless.js",
    "formal.js",
    "quantifiers.js",
];

const DISJUNCTIONS: [&str; 1] = ["regexp/no-dupe-disjunctions"];

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn rule(row: &Row) -> &str {
    row[1].as_str().unwrap_or_default()
}

fn file(row: &Row) -> &str {
    row[0].as_str().unwrap_or_default()
}

/// The rows of the files no rule threw on, sorted, and the files whose regexp rules were handed back.
fn split(rows: &[Row]) -> (Vec<String>, Vec<String>) {
    let left: Vec<String> = rows
        .iter()
        .filter(|row| rule(row).starts_with('!') || rule(row) == "_HandBack")
        .map(|row| file(row).to_string())
        .collect();
    let mut kept: Vec<String> = rows
        .iter()
        .filter(|row| !left.iter().any(|name| name == file(row)))
        .map(|row| serde_json::to_string(row).expect("text"))
        .collect();
    kept.sort();
    (kept, left)
}

fn engine_rows(folder: &str, files: &[&str], setting: &str) -> Vec<Row> {
    engine_rows_of(&RULES, folder, files, setting)
}

fn engine_rows_of(rules: &[&str], folder: &str, files: &[&str], setting: &str) -> Vec<Row> {
    let fixtures = tests().join("fixtures").join(folder);
    let list = std::env::temp_dir().join(format!(
        "nitpicker-engine-regexp-{}-{}.tsv",
        files.join("-"),
        std::process::id()
    ));
    let lines: Vec<String> = files
        .iter()
        .map(|name| format!("{}\t{name}{setting}", fixtures.join(name).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &rules.join(","), "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    lint_rows::rows(&output.stdout)
}

fn expected(name: &str) -> Vec<Row> {
    let file = tests().join("expected").join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(file).expect("rows")).expect("json")
}

#[test]
fn regexp_rules_match_the_plugin() {
    let (engine, left) = split(&engine_rows("typescript-regexp", &FILES, ""));
    let (plugin, thrown) = split(&expected("typescript-regexp"));
    assert_eq!(engine, plugin);
    assert_eq!(left, ["handback.js"]);
    assert_eq!(thrown, ["handback.js"]);
}

#[test]
fn a_hand_back_names_only_the_regexp_rules_and_keeps_the_file() {
    let rows = engine_rows("typescript-regexp", &["handback.js"], "");
    let rules: Vec<&str> = rows.iter().map(rule).collect();
    assert_eq!(rules, ["_HandBack"]);
    assert_eq!(rows[0][4].as_str().unwrap_or_default(), RULES.join(","));
}

#[test]
fn regexp_rules_follow_the_declared_global_objects() {
    let (engine, _) = split(&engine_rows(
        "typescript-regexp",
        &["sources.js"],
        "\tregexp/globals=RegExp,globalThis,window,self,global",
    ));
    let (plugin, _) = split(&expected("typescript-regexp-globals"));
    assert_eq!(engine, plugin);
}

#[test]
fn regexp_rules_on_the_analysis_and_automata_match_the_plugin() {
    let (engine, left) = split(&engine_rows("typescript-regexp-analysis", &ANALYSIS, ""));
    let (plugin, thrown) = split(&expected("typescript-regexp-analysis"));
    assert_eq!(engine, plugin);
    assert_eq!(left, ["endless.js"]);
    assert_eq!(thrown, ["endless.js"]);
}

#[test]
fn duplicate_disjunctions_match_the_plugin_and_overlaps_go_back() {
    let (engine, left) = split(&engine_rows_of(
        &DISJUNCTIONS,
        "typescript-regexp-disjunctions",
        &["cases.js", "overlap.js"],
        "",
    ));
    let rows: Vec<Row> = expected("typescript-regexp-disjunctions")
        .into_iter()
        .filter(|row| file(row) != "overlap.js")
        .collect();
    let (plugin, thrown) = split(&rows);
    assert_eq!(engine, plugin);
    assert_eq!(left, ["overlap.js"]);
    assert!(thrown.is_empty());
}
