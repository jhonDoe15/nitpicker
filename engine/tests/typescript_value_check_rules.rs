//! Runs the engine's index bound, count, NaN, flag parameter, precondition, URL parse and prototype key rules on
//! fixtures, one case per file, and compares the findings with what the ESLint-plugin rules reported for the same
//! files. The expected file comes from `parity/typescript-lint-expected.mts <list> <out> <RULES>`, with the list built
//! from the fixtures folder.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "no-index-bound-off-by-one,no-negative-count,no-nan-only-check,no-boolean-flag-parameter,no-unhandled-url-parse,no-mismatched-precondition-message,no-prototype-key-access";

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

/// The fixture files under `dir`, as paths relative to the fixtures folder: that path is what the rule sees, so a
/// file under `scripts/` meets the tooling exemption.
fn collect(dir: &Path, prefix: &str, names: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("fixtures") {
        let entry = entry.expect("entry");
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            collect(&entry.path(), &format!("{name}/"), names);
        } else {
            names.push(name);
        }
    }
}

#[test]
fn value_check_rules_report_what_the_eslint_rules_report() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-value-checks");
    let mut names = Vec::new();
    collect(&fixtures, "", &mut names);
    names.sort();
    let lines: Vec<String> = names
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-value-checks-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found = sorted(lint_rows::rows(&output.stdout));
    let expected_file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("typescript-value-checks.json");
    let expected: Vec<Row> =
        sorted(serde_json::from_str(&std::fs::read_to_string(expected_file).expect("rows")).expect("json"));
    assert!(!expected.is_empty());
    assert_eq!(found, expected);
}
