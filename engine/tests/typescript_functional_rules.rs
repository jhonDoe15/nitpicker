//! eslint-plugin-functional's no-classes, no-let and no-this-expressions on the engine against what oxlint reports
//! when it runs the plugin's rules as a JS plugin with their default options, as nitpicker ran them. The expected
//! rows come from `parity/typescript-functional-rules-expected.mts tests/fixtures/typescript-functional-rules <out>`.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: [&str; 3] = [
    "functional/no-classes",
    "functional/no-let",
    "functional/no-this-expressions",
];
const FINDING_CELLS: usize = 7;

fn sorted(rows: Vec<Row>) -> Vec<Row> {
    let mut rows: Vec<Row> = rows
        .into_iter()
        .map(|row| row.into_iter().take(FINDING_CELLS).collect())
        .collect();
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn listed(fixtures: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect()
}

#[test]
fn functional_rules_report_what_oxlint_reports_with_the_plugin_rules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-functional-rules");
    let list = std::env::temp_dir().join(format!("nitpicker-engine-functional-rules-{}.tsv", std::process::id()));
    std::fs::write(&list, listed(&fixtures).join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &RULES.join(","), "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    assert!(
        found.iter().all(|row| row[1] != "!parse"),
        "the engine reads every fixture"
    );
    let expected_file = root.join("expected").join("typescript-functional-rules.json");
    let text = std::fs::read_to_string(expected_file).expect("expected");
    let expected: Vec<Row> = serde_json::from_str(&text).expect("json");
    let reporting: std::collections::BTreeSet<&str> = expected.iter().filter_map(|row| row[1].as_str()).collect();
    assert_eq!(reporting.len(), RULES.len(), "every rule reports in the fixtures");
    assert_eq!(sorted(found), sorted(expected));
}
