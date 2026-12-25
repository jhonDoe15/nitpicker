//! The effect dependency rule on the engine against what its ESLint-plugin rule reports for the same project.
//! The expected rows come from `parity/typescript-lint-expected.mts <list> <out> <rule>`.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULE: &str = "react-no-unstable-hook-dependency";
const FILES: [&str; 10] = [
    "app/src/hooks/build.ts",
    "app/src/hooks/use-filters.ts",
    "app/src/hooks/use-rows.ts",
    "app/src/hooks/index.ts",
    "app/src/ui/panel.tsx",
    "app/src/hooks/own-default.ts",
    "app/src/hooks/shapes.ts",
    "app/src/hooks/stable.ts",
    "app/src/hooks/barrel.ts",
    "app/src/ui/edges.tsx",
];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

#[test]
fn the_dependency_rule_reports_what_the_eslint_rule_reports() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-react-hook-values");
    let lines: Vec<String> = FILES
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-react-hook-values-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULE, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let expected_file = root.join("expected").join("typescript-react-hook-values.json");
    let expected: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(expected_file).expect("rows")).expect("json");
    assert!(found.iter().all(|row| row[7][0][0] == "without-react-compiler"));
    assert_eq!(
        sorted(found.iter().map(|row| row[..7].to_vec()).collect()),
        sorted(expected)
    );
}
