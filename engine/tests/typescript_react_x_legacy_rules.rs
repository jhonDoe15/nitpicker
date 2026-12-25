//! The react-x and react-dom rules on React APIs, component placement and unstable values, on the engine against what
//! the React preset's ESLint-plugin rules report for the same files, without the preset's hints. Every rule runs on every fixture folder. The expected rows come from
//! `parity/react-x-rules-expected.mts <list> <out> <rules>`, which reads React 19; the reports of
//! `no-unstable-context-value` on a provider named as a context, which the rule makes only from React 19 on, carry
//! that condition for the preset to check.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: [&str; 10] = [
    "react-dom/no-script-url",
    "react-x/no-class-component",
    "react-x/no-context-provider",
    "react-x/no-create-ref",
    "react-x/no-duplicate-key",
    "react-x/no-forward-ref",
    "react-x/no-nested-component-definitions",
    "react-x/no-nested-lazy-component-declarations",
    "react-x/no-unstable-context-value",
    "react-x/no-unstable-default-props",
];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn listed(fixtures: &Path) -> Vec<String> {
    let mut lines = Vec::new();
    for rule in RULES {
        let folder = rule.split('/').nth(1).expect("plugin rule");
        let mut names: Vec<String> = std::fs::read_dir(fixtures.join(folder))
            .expect("rule fixtures")
            .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        lines.extend(
            names
                .iter()
                .map(|name| format!("{}\t{folder}/{name}", fixtures.join(folder).join(name).display())),
        );
    }
    lines
}

#[test]
fn react_x_legacy_rules_report_what_the_eslint_rules_report() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-react-x-legacy-rules");
    let list = std::env::temp_dir().join(format!(
        "nitpicker-engine-react-x-legacy-rules-{}.tsv",
        std::process::id()
    ));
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
        &std::fs::read_to_string(root.join("expected").join("typescript-react-x-legacy-rules.json")).expect("expected"),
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
