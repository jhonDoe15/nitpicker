//! The preset's eslint-plugin-cypress and eslint-plugin-playwright rules on the engine against what oxlint reports when
//! it runs them as JS plugins, with the preset's hints and file gates. The expected rows come from
//! `parity/browser-test-rules-expected.mts <list> <out> oxlint` over the fixture folder, where the files under
//! `declared/` are linted with `cy` declared a global (`cypress/declared-cy=1` on the engine's list).
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: [&str; 8] = [
    "cypress/no-assigning-return-values",
    "cypress/no-async-tests",
    "cypress/no-pause",
    "playwright/missing-playwright-await",
    "playwright/no-element-handle",
    "playwright/no-networkidle",
    "playwright/no-page-pause",
    "playwright/prefer-web-first-assertions",
];
const FILES: [&str; 5] = [
    "checkout.spec.ts",
    "declared/visit.cy.js",
    "helpers.ts",
    "orders.cy.ts",
    "search.spec.ts",
];
const DECLARED: &str = "cypress/declared-cy=1";

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

#[test]
fn browser_test_rules_report_what_oxlint_reports_with_the_plugins() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-browser-tests");
    let lines: Vec<String> = FILES
        .iter()
        .map(|name| {
            let setting = if name.starts_with("declared/") { DECLARED } else { "" };
            format!("{}\t{name}\t{setting}", fixtures.join(name).display())
        })
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-browser-tests-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &RULES.join(","), "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let text =
        std::fs::read_to_string(root.join("expected").join("typescript-browser-test-rules.json")).expect("expected");
    let expected: Vec<Row> = serde_json::from_str(&text).expect("json");
    let reporting: std::collections::BTreeSet<&str> = expected.iter().filter_map(|row| row[1].as_str()).collect();
    assert_eq!(reporting.len(), RULES.len(), "every rule reports in the fixtures");
    assert!(
        !expected
            .iter()
            .any(|row| row[0] == "declared/visit.cy.js" || row[0] == "search.spec.ts")
    );
    assert_eq!(sorted(found), sorted(expected));
}
