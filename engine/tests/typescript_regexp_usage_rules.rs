//! Runs the engine's ports of the eslint-plugin-regexp rules that follow where a regular expression is used, and
//! compares the findings with what the plugin reported for the same files. The expected file comes from
//! `parity/regexp-lint-expected.mts <list> <out> <the rules>` run on the fixtures. A file whose types the engine can't
//! read the way the plugin does is one whose regexp rules the engine hands back to ESLint.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: [&str; 5] = [
    "regexp/no-lazy-ends",
    "regexp/no-missing-g-flag",
    "regexp/no-useless-dollar-replacements",
    "regexp/no-useless-flag",
    "regexp/no-useless-non-capturing-group",
];

const FILES: [&str; 6] = [
    "flags.js",
    "groups.js",
    "handback.js",
    "jsdoc.js",
    "strings.js",
    "typed.ts",
];

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn file(row: &Row) -> &str {
    row[0].as_str().unwrap_or_default()
}

fn left(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter(|row| {
            row[1]
                .as_str()
                .is_some_and(|rule| rule.starts_with('!') || rule == "_HandBack")
        })
        .map(|row| file(row).to_string())
        .collect()
}

fn sorted(rows: &[Row], skip: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = rows
        .iter()
        .filter(|row| !skip.iter().any(|name| name == file(row)))
        .map(|row| serde_json::to_string(row).expect("text"))
        .collect();
    kept.sort();
    kept
}

fn engine_rows() -> Vec<Row> {
    let fixtures = tests().join("fixtures").join("typescript-regexp-usage");
    let list = std::env::temp_dir().join(format!("nitpicker-engine-regexp-usage-{}.tsv", std::process::id()));
    let lines: Vec<String> = FILES
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &RULES.join(","), "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    lint_rows::rows(&output.stdout)
}

#[test]
fn usage_rules_match_the_plugin() {
    let engine = engine_rows();
    let file = tests().join("expected").join("typescript-regexp-usage.json");
    let plugin: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(file).expect("rows")).expect("json");
    let handed_back = left(&engine);
    assert_eq!(handed_back, ["handback.js"]);
    assert_eq!(sorted(&engine, &handed_back), sorted(&plugin, &handed_back));
}
