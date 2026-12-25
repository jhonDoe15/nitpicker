//! Runs the engine's port of regexp/no-super-linear-backtracking and compares the findings with what the plugin
//! reported for the same files. The expected file comes from `parity/regexp-lint-expected.mts <list> <out> <the rule>`
//! run on the fixtures. A file where the plugin's own fix throws, as refa's automaton runs out of nodes, is one whose
//! regexp rules the engine hands back to ESLint; the same pattern split over two strings asks no fix and stays.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULE: &str = "regexp/no-super-linear-backtracking";

const FILES: [&str; 4] = ["cases.js", "handback.js", "unfixable.js", "uses.js"];

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn file(row: &Row) -> &str {
    row[0].as_str().unwrap_or_default()
}

fn left(rows: &[Row]) -> Vec<String> {
    let handed = |row: &&Row| {
        row[1]
            .as_str()
            .is_some_and(|rule| rule.starts_with('!') || rule == "_HandBack")
    };
    rows.iter().filter(handed).map(|row| file(row).to_string()).collect()
}

fn sorted(rows: &[Row], skip: &[String]) -> Vec<String> {
    let kept_row = |row: &&Row| !skip.iter().any(|name| name == file(row));
    let mut kept: Vec<String> = rows
        .iter()
        .filter(kept_row)
        .map(|row| serde_json::to_string(row).expect("text"))
        .collect();
    kept.sort();
    kept
}

fn engine_rows() -> Vec<Row> {
    let fixtures = tests().join("fixtures").join("typescript-regexp-backtracking");
    let list = std::env::temp_dir().join(format!(
        "nitpicker-engine-regexp-backtracking-{}.tsv",
        std::process::id()
    ));
    let lines: Vec<String> = FILES
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let arguments = ["typescript-lint", "--rules", RULE, "--files"];
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(arguments)
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    lint_rows::rows(&output.stdout)
}

#[test]
fn backtracking_matches_the_plugin() {
    let engine = engine_rows();
    let file = tests().join("expected").join("typescript-regexp-backtracking.json");
    let plugin: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(file).expect("rows")).expect("json");
    let handed_back = left(&engine);
    assert_eq!(handed_back, ["handback.js"]);
    assert_eq!(sorted(&engine, &handed_back), sorted(&plugin, &handed_back));
}
