//! Runs the engine's react-mutation-drops-failure rule on fixtures and compares the findings with what the ESLint-plugin rule
//! reported for the same files. The expected file comes from
//! `parity/typescript-lint-expected.mts <list> <out> react-mutation-drops-failure`. The engine leaves the project-wide
//! `MutationCache` exemption to its caller, so every row carries that condition as its eighth element.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "react-mutation-drops-failure";
const FILES: [&str; 3] = ["api.ts", "panel.tsx", "hooks.tsx"];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

#[test]
fn react_mutation_rule_reports_what_the_eslint_rule_reports() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-react-mutations");
    let lines: Vec<String> = FILES
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-react-mutations-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let mut found: Vec<Row> = lint_rows::rows(&output.stdout);
    assert!(!found.is_empty());
    let condition = serde_json::json!([["no-central-mutation-handler", ""]]);
    for row in &mut found {
        assert_eq!(row.get(7), Some(&condition), "{row:?}");
        row.truncate(7);
    }
    let expected_file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("typescript-react-mutations.json");
    let expected: Vec<Row> =
        sorted(serde_json::from_str(&std::fs::read_to_string(expected_file).expect("rows")).expect("json"));
    assert_eq!(sorted(found), expected);
}
