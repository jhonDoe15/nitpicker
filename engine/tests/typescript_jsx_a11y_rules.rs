//! Runs the engine's ports of the eslint-plugin-jsx-a11y-x rules on fixtures and compares the findings with what the
//! plugin reported for the same files with the React preset's options. The expected file comes from
//! `parity/jsx-a11y-expected.mts <list> <out> <the rules>` run on the fixtures; a file the plugin throws on is one
//! where the engine hands the throwing rules back with a `_HandBack` row. `typescript-jsx-a11y-differences.json` lists
//! the plugin's rows the engine leaves out on purpose: the known differences of `docs/typescript-strict-preset/react.md`,
//! each with a `differences-*.tsx` fixture that keeps the reported twin.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

const FILES: [&str; 6] = [
    "aria.tsx",
    "content.tsx",
    "forms.tsx",
    "handback.tsx",
    "interactions.tsx",
    "tabbing.tsx",
];
const DIFFERENCES: [&str; 4] = [
    "differences-cells.tsx",
    "differences-handlers.tsx",
    "differences-labels.tsx",
    "differences-roles.tsx",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// The rule ids the engine lists in `rules/jsx_a11y/mod.rs`.
fn rules() -> Vec<String> {
    let source = std::fs::read_to_string(root().join("src/typescript/rules/jsx_a11y/mod.rs")).expect("module");
    source
        .split('"')
        .filter(|text| text.starts_with("jsx-a11y/"))
        .map(str::to_string)
        .collect()
}

fn rule(row: &Row) -> &str {
    row[1].as_str().unwrap_or_default()
}

fn file(row: &Row) -> &str {
    row[0].as_str().unwrap_or_default()
}

/// The rows of the files no rule threw on, sorted, and the files some rule threw on or handed back.
fn split(rows: Vec<Row>) -> (Vec<String>, Vec<String>) {
    let mut left: Vec<String> = rows
        .iter()
        .filter(|row| rule(row).starts_with('!') || rule(row) == "_HandBack")
        .map(|row| file(row).to_string())
        .collect();
    left.dedup();
    let mut kept: Vec<String> = rows
        .iter()
        .filter(|row| !left.iter().any(|name| name == file(row)))
        .map(|row| serde_json::to_string(row).expect("text"))
        .collect();
    kept.sort();
    (kept, left)
}

fn engine_rows(files: &[&str]) -> Vec<Row> {
    let fixtures = root().join("tests/fixtures/typescript-jsx-a11y");
    let list = std::env::temp_dir().join(format!(
        "nitpicker-engine-jsx-a11y-{}-{}.tsv",
        files.join("-"),
        std::process::id()
    ));
    let lines: Vec<String> = files
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let arguments = ["typescript-lint", "--rules", &rules().join(","), "--files"];
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(arguments)
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    lint_rows::rows(&output.stdout)
}

fn read(name: &str) -> Vec<Row> {
    let file = root().join("tests/expected").join(name);
    serde_json::from_str(&std::fs::read_to_string(file).expect("rows")).expect("json")
}

/// The plugin's rows without the ones the engine leaves out on purpose.
fn expected() -> Vec<Row> {
    let left_out = read("typescript-jsx-a11y-differences.json");
    read("typescript-jsx-a11y.json")
        .into_iter()
        .filter(|row| !left_out.contains(row))
        .collect()
}

#[test]
fn jsx_a11y_rules_match_the_plugin() {
    assert_eq!(rules().len(), 35);
    let files: Vec<&str> = FILES.iter().chain(DIFFERENCES.iter()).copied().collect();
    let (engine, left) = split(engine_rows(&files));
    let (plugin, thrown) = split(expected());
    assert_eq!(engine, plugin);
    assert_eq!(left, ["handback.tsx"]);
    assert_eq!(thrown, ["handback.tsx"]);
}

#[test]
fn every_left_out_row_is_one_the_plugin_reports() {
    let plugin = read("typescript-jsx-a11y.json");
    assert!(
        read("typescript-jsx-a11y-differences.json")
            .iter()
            .all(|row| plugin.contains(row))
    );
}

#[test]
fn a_hand_back_names_the_rules_that_throw_or_meet_a_bigint_and_keeps_the_others() {
    let rows = engine_rows(&["handback.tsx"]);
    let handed: Vec<&Row> = rows.iter().filter(|row| rule(row) == "_HandBack").collect();
    assert_eq!(handed.len(), 1);
    let names = handed[0][4].as_str().unwrap_or_default();
    let expected = [
        "jsx-a11y/anchor-ambiguous-text",
        "jsx-a11y/aria-proptypes",
        "jsx-a11y/prefer-tag-over-role",
        "jsx-a11y/role-supports-aria-props",
    ];
    assert_eq!(names, expected.join(","));
    assert!(rows.iter().any(|row| rule(row) == "jsx-a11y/alt-text"));
    assert!(rows.iter().all(|row| !expected.contains(&rule(row))));
}
