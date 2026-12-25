//! The eslint-plugin-jest rules the engine ports against what the plugin reports with the options nitpicker's preset
//! gives them: the five parity rules on `typescript-jest`, the four option-less test rules on `typescript-jest-tests`,
//! and the four test-structure rules on `typescript-jest-blocks`. The expected rows come from
//! `parity/typescript-jest-expected.mts tests/fixtures/<fixtures> <out> [parity|tests|blocks]`.
mod lint_rows;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Numbers the file lists of one test process: the tests run in parallel threads and each writes its own list.
static LISTS: AtomicUsize = AtomicUsize::new(0);

type Row = Vec<serde_json::Value>;

const OPTIONS: [(&str, &str); 5] = [
    (
        "jest/expect-expect",
        r#"[{"assertFunctionNames":["expect","assert","expectTypeOf","assertType"]}]"#,
    ),
    ("jest/no-conditional-expect", "[]"),
    ("jest/no-conditional-in-test", "[]"),
    ("jest/no-identical-title", "[]"),
    ("jest/valid-expect", "[]"),
];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

const TEST_RULES: [&str; 4] = [
    "jest/no-commented-out-tests",
    "jest/no-disabled-tests",
    "jest/no-focused-tests",
    "jest/no-mocks-import",
];

const BLOCK_RULES: [&str; 4] = [
    "jest/no-standalone-expect",
    "jest/valid-describe-callback",
    "jest/valid-expect-in-promise",
    "jest/valid-title",
];

fn engine_rows(fixtures: &Path, rules: &[&str], settings: &[String]) -> Vec<Row> {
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
        "nitpicker-engine-jest-{}-{}.tsv",
        std::process::id(),
        LISTS.fetch_add(1, Ordering::Relaxed)
    ));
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

#[test]
fn jest_rules_report_what_the_plugin_reports() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let settings: Vec<String> = OPTIONS
        .iter()
        .map(|(rule, given)| format!("{rule}.options={given}"))
        .collect();
    let rules: Vec<&str> = OPTIONS.iter().map(|(rule, _)| *rule).collect();
    let found = engine_rows(&root.join("fixtures").join("typescript-jest"), &rules, &settings);
    let text = std::fs::read_to_string(root.join("expected").join("typescript-jest.json")).expect("expected");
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
    let rules: Vec<&str> = OPTIONS.iter().map(|(rule, _)| *rule).collect();
    let found = engine_rows(&root.join("fixtures").join("typescript-jest"), &rules, &settings);
    assert!(!found.is_empty());
    assert!(found.iter().all(|row| row[1] == OPTIONS[3].0));
}

fn option_less_rows(fixtures: &str, rules: &[&str]) -> (Vec<Row>, Vec<Row>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let settings: Vec<String> = rules.iter().map(|rule| format!("{rule}.options=[]")).collect();
    let found = engine_rows(&root.join("fixtures").join(fixtures), rules, &settings);
    let text = std::fs::read_to_string(root.join("expected").join(format!("{fixtures}.json"))).expect("expected");
    (sorted(found), sorted(serde_json::from_str(&text).expect("json")))
}

#[test]
fn jest_test_rules_report_what_the_plugin_reports() {
    let (found, expected) = option_less_rows("typescript-jest-tests", &TEST_RULES);
    assert_eq!(found, expected);
}

#[test]
fn jest_block_rules_report_what_the_plugin_reports() {
    let (found, expected) = option_less_rows("typescript-jest-blocks", &BLOCK_RULES);
    assert_eq!(found, expected);
}

fn expected_rows(fixtures: &str) -> Vec<Row> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let text = std::fs::read_to_string(root.join("expected").join(format!("{fixtures}.json"))).expect("expected");
    serde_json::from_str(&text).expect("json")
}

/// The preset's `node-test` and `mocha` namespaces run the structure rules on the same walk. On files that take the
/// test functions from globals, which every runner resolves alike, they report the jest rows under their own names.
#[test]
fn node_test_and_mocha_report_what_jest_reports_on_global_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let sets: [(&str, &[&str]); 2] = [
        ("typescript-jest-tests", &TEST_RULES[..3]),
        ("typescript-jest-blocks", &BLOCK_RULES),
    ];
    for namespace in ["node-test", "mocha"] {
        for (fixtures, rules) in sets {
            let renamed = |rule: &str| rule.replacen("jest", namespace, 1);
            let ids: Vec<String> = rules.iter().map(|rule| renamed(*rule)).collect();
            let names: Vec<&str> = ids.iter().map(String::as_str).collect();
            let settings: Vec<String> = ids.iter().map(|rule| format!("{rule}.options=[]")).collect();
            let found = engine_rows(&root.join("fixtures").join(fixtures), &names, &settings);
            let expected: Vec<Row> = expected_rows(fixtures)
                .into_iter()
                .filter_map(|mut row| {
                    let rule = row[1].as_str().filter(|rule| rules.contains(rule))?.to_string();
                    row[1] = renamed(rule.as_str()).into();
                    Some(row)
                })
                .collect();
            assert!(!expected.is_empty());
            assert_eq!(sorted(found), sorted(expected), "{namespace} on {fixtures}");
        }
    }
}

/// Each namespace takes its test functions from its own package: `@jest/globals`, `node:test` (also as a default
/// import or a whole `require`, as the preset's `node-test` plugin presents them) and `mocha`.
#[test]
fn each_runner_resolves_imports_from_its_own_package() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let rules = [
        "jest/no-focused-tests",
        "node-test/no-focused-tests",
        "mocha/no-focused-tests",
    ];
    let settings: Vec<String> = rules.iter().map(|rule| format!("{rule}.options=[]")).collect();
    let found = engine_rows(
        &root.join("fixtures").join("typescript-runner-imports"),
        &rules,
        &settings,
    );
    assert_eq!(sorted(found), sorted(expected_rows("typescript-runner-imports")));
}
