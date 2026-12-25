//! Runs the engine's lint rules on fixtures and compares the findings with what the ESLint rules reported for
//! the same files. The expected files come from `parity/typescript-lint-expected.mts`.
mod lint_rows;
use std::path::Path;
use std::process::Command;

/// A finding as written: file, rule, line, column, message, and the end of the range when there is one.
type Row = Vec<serde_json::Value>;

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn rows(path: &Path) -> Vec<Row> {
    sorted(serde_json::from_str(&std::fs::read_to_string(path).expect("rows")).expect("json"))
}

#[test]
fn testing_library_findings_match_the_plugin() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-lint");
    let mut names: Vec<String> = std::fs::read_dir(&fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-lint-{}.tsv", std::process::id()));
    let out = std::env::temp_dir().join(format!("nitpicker-engine-lint-{}.json", std::process::id()));
    let lines: Vec<String> = names
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint"])
        .arg("--files")
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let found: Vec<Row> = sorted(lint_rows::rows(std::fs::read(&out).expect("report")))
        .into_iter()
        .filter(|row| row[1].as_str().is_some_and(|rule| rule.starts_with("testing-library/")))
        .collect();
    let expected = rows(&root.join("expected").join("typescript-lint.json"));
    let _ = std::fs::remove_file(&list);
    let _ = std::fs::remove_file(&out);
    assert_eq!(found, expected);
    let reporting: std::collections::BTreeSet<&str> = expected.iter().filter_map(|row| row[1].as_str()).collect();
    assert_eq!(reporting.len(), 15, "every rule reports in the fixtures");
}

const SCOPED: [&str; 3] = [
    "src/direct.test.tsx",
    "src/no-react.test.ts",
    "src/through-helper.test.ts",
];

fn engine_on_scope_fixtures(arguments: &[&str]) -> String {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-scope");
    let list = std::env::temp_dir().join(format!(
        "nitpicker-engine-scope-{}-{}.tsv",
        arguments[0],
        std::process::id()
    ));
    let lines: Vec<String> = SCOPED
        .iter()
        .map(|name| format!("{}\t{name}", project.join(name).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(arguments)
        .arg("--files")
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .expect("text")
        .replace(&format!("{}/", project.display()), "")
}

#[test]
fn imports_resolve_through_the_path_mapping_of_the_nearest_config() {
    let expected = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("typescript-scope-imports.jsonl");
    let found = engine_on_scope_fixtures(&["typescript-imports"]);
    let (header, lines) = found.split_once('\n').expect("header line");
    assert!(header.contains("\"command\":\"typescript-imports\""), "{header}");
    assert_eq!(lines, std::fs::read_to_string(expected).expect("expected"));
}

fn testing_library(found: Vec<Row>) -> Vec<Row> {
    found
        .into_iter()
        .filter(|row| row[1].as_str().is_some_and(|rule| rule.starts_with("testing-library/")))
        .collect()
}

#[test]
fn a_test_file_takes_its_utilities_from_the_helper_its_imports_reach() {
    let expected = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("typescript-scope.json");
    let found: Vec<Row> = lint_rows::rows(engine_on_scope_fixtures(&[
        "typescript-lint",
        "--testing-library-scope",
    ]));
    assert_eq!(sorted(testing_library(found)), rows(&expected));
    let unscoped: Vec<Row> = testing_library(lint_rows::rows(engine_on_scope_fixtures(&["typescript-lint"])));
    assert_eq!(unscoped.len(), 1, "without the scope only the direct import counts");
}

const REACT_TESTS: [&str; 4] = [
    "hover.test.tsx",
    "internals.test.tsx",
    "keyboard.test.tsx",
    "outside.test.ts",
];
const REACT_TEST_RULES: &str = "hover-test-needs-keyboard,react-test-no-implementation-details";

#[test]
fn react_test_rules_report_what_the_eslint_rules_report() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-react-tests");
    let list = std::env::temp_dir().join(format!("nitpicker-engine-react-tests-{}.tsv", std::process::id()));
    let lines: Vec<String> = REACT_TESTS
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", REACT_TEST_RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    assert_eq!(
        sorted(found),
        rows(&root.join("expected").join("typescript-react-tests.json"))
    );
}

fn own_render_rows(setting: Option<&str>) -> Vec<Row> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-scope");
    let name = "src/own-render.test.tsx";
    let list = std::env::temp_dir().join(format!(
        "nitpicker-engine-own-render-{}-{}.tsv",
        setting.is_some(),
        std::process::id()
    ));
    let extra = setting
        .map(|value| format!("\ttesting-library/fallback-utils-module={value}"))
        .unwrap_or_default();
    std::fs::write(&list, format!("{}\t{name}{extra}", project.join(name).display())).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--testing-library-scope"])
        .arg("--files")
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    testing_library(lint_rows::rows(&output.stdout))
}

#[test]
fn a_file_that_reaches_no_helper_takes_the_projects_utils_module() {
    let found = own_render_rows(Some("own-render"));
    assert_eq!(found.len(), 1, "the project's own render helper counts: {found:?}");
    assert_eq!(found[0][1], "testing-library/prefer-screen-queries");
    assert!(
        own_render_rows(None).is_empty(),
        "the default module does not match the helper"
    );
}
