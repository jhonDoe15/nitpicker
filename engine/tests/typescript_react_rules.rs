//! The React form and effect rules on the engine against what their ESLint-plugin rules report for the same files.
//! Every rule runs on every fixture folder. The expected rows come from
//! `parity/typescript-lint-expected.mts <list> <out> <rules>`.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: [&str; 17] = [
    "no-runtime-exclusive-props-check",
    "react-controlled-input",
    "react-effect-needs-dependencies",
    "react-field-has-label",
    "react-no-direct-dom",
    "react-no-eager-initial-value",
    "react-no-effect-data-fetching",
    "react-no-effect-derived-state",
    "react-no-effect-event-handling",
    "react-no-hardcoded-colors",
    "react-no-leaked-effect-resource",
    "react-no-out-of-order-response",
    "react-no-random-key",
    "react-no-render-side-effect",
    "react-no-stale-state-update",
    "react-pure-state-updater",
    "react-single-styling-approach",
];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn listed(fixtures: &Path) -> Vec<String> {
    let mut lines = Vec::new();
    for rule in RULES {
        let mut names: Vec<String> = std::fs::read_dir(fixtures.join(rule))
            .expect("rule fixtures")
            .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        lines.extend(
            names
                .iter()
                .map(|name| format!("{}\t{rule}/{name}", fixtures.join(rule).join(name).display())),
        );
    }
    lines
}

#[test]
fn react_rules_report_what_the_eslint_rules_report() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-react-rules");
    let list = std::env::temp_dir().join(format!("nitpicker-engine-react-rules-{}.tsv", std::process::id()));
    std::fs::write(&list, listed(&fixtures).join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &RULES.join(","), "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let expected: Vec<Row> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-react-rules.json")).expect("expected"),
    )
    .expect("json");
    let reporting: std::collections::BTreeSet<String> = expected
        .iter()
        .filter_map(|row| row[1].as_str())
        .map(str::to_string)
        .collect();
    assert_eq!(sorted(found), sorted(expected));
    assert_eq!(reporting.len(), RULES.len(), "every rule reports in the fixtures");
}
