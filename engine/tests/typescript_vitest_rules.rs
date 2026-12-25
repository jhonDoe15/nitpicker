//! The six @vitest/eslint-plugin rules the engine ports against what the plugin reports with the options nitpicker's
//! preset gives them. The expected rows come from
//! `parity/typescript-vitest-expected.mts tests/fixtures/typescript-vitest <out>`.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const OPTIONS: [(&str, &str); 6] = [
    (
        "vitest/expect-expect",
        r#"[{"assertFunctionNames":["expect","assert","expectTypeOf","assertType"]}]"#,
    ),
    ("vitest/no-conditional-expect", "[]"),
    ("vitest/no-conditional-in-test", "[]"),
    ("vitest/no-identical-title", "[]"),
    ("vitest/valid-expect", r#"[{"maxArgs":2}]"#),
    ("vitest/no-focused-tests", r#"[{"fixable":true}]"#),
];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn engine_rows(fixtures: &Path, settings: &[String]) -> Vec<Row> {
    let mut names: Vec<String> = std::fs::read_dir(fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let lines: Vec<String> = names
        .iter()
        .map(|name| format!("{}\t{name}\t{}", fixtures.join(name).display(), settings.join("\t")))
        .collect();
    let list = std::env::temp_dir().join(format!(
        "nitpicker-engine-vitest-{}-{}.tsv",
        std::process::id(),
        settings.len()
    ));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let rules: Vec<&str> = OPTIONS.iter().map(|(rule, _)| *rule).collect();
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &rules.join(","), "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    lint_rows::rows(&output.stdout)
}

#[test]
fn vitest_rules_report_what_the_plugin_reports() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let settings: Vec<String> = OPTIONS
        .iter()
        .map(|(rule, given)| format!("{rule}.options={given}"))
        .collect();
    let found = engine_rows(&root.join("fixtures").join("typescript-vitest"), &settings);
    let text = std::fs::read_to_string(root.join("expected").join("typescript-vitest.json")).expect("expected");
    let expected: Vec<Row> = serde_json::from_str(&text).expect("json");
    let reporting: std::collections::BTreeSet<String> = expected
        .iter()
        .filter_map(|row| row[1].as_str().map(str::to_owned))
        .collect();
    assert_eq!(sorted(found), sorted(expected));
    assert_eq!(reporting.len(), OPTIONS.len(), "every rule reports in the fixtures");
}

#[test]
fn a_file_without_a_rules_options_does_not_run_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let settings = vec![format!("{}.options={}", OPTIONS[3].0, OPTIONS[3].1)];
    let found = engine_rows(&root.join("fixtures").join("typescript-vitest"), &settings);
    assert!(!found.is_empty());
    assert!(found.iter().all(|row| row[1] == OPTIONS[3].0));
}
