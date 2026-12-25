//! The React store and memo rules on the engine against what their ESLint-plugin rules report for the same projects.
//! The expected rows come from `parity/typescript-lint-expected.mts <list> <out> <rules>`. The engine leaves the
//! question whether the project compiles its components to its caller and carries it as the eighth element of a row:
//! the rows the plugin reports are the ones whose questions it answers yes.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "react-no-unstable-memo-props,react-no-unstable-selector-result,react-no-unstable-store-subscribe";
const FILES: [&str; 7] = [
    "app/src/state/rows.tsx",
    "app/src/state/stores.ts",
    "app/src/ui/derived.tsx",
    "app/src/ui/list.tsx",
    "app/src/ui/panel.tsx",
    "app/src/ui/subscribe.tsx",
    "compiled-app/src/compiled.tsx",
];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

#[test]
fn store_rules_report_what_the_eslint_rules_report() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-react-stores");
    let lines: Vec<String> = FILES
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-react-stores-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let expected_file = root.join("expected").join("typescript-react-stores.json");
    let expected: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(expected_file).expect("rows")).expect("json");
    let (asked, plain): (Vec<Row>, Vec<Row>) = found
        .into_iter()
        .partition(|row| row.get(7).is_some_and(|conditions| !conditions.is_null()));
    let questions: std::collections::BTreeSet<String> = asked
        .iter()
        .map(|row| row[7][0][0].as_str().unwrap_or_default().to_string())
        .collect();
    let kept: Vec<Row> = asked
        .iter()
        .map(|row| row[..7].to_vec())
        .filter(|row| expected.contains(row))
        .collect();
    let denied = asked.len() - kept.len();
    assert_eq!(
        sorted([plain.clone(), kept].concat()),
        sorted(expected.clone()),
        "plain and answered rows"
    );
    assert!(plain.iter().all(|row| row.len() == 7));
    assert_eq!(questions.into_iter().collect::<Vec<_>>(), ["without-react-compiler"]);
    assert_eq!(
        denied, 2,
        "the subscribe function and the memo props of the compiled project are asked about and not kept"
    );
    let reporting: std::collections::BTreeSet<&str> = expected.iter().filter_map(|row| row[1].as_str()).collect();
    assert_eq!(reporting.len(), 3, "every rule reports in the fixtures");
}
