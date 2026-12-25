//! The process, async, lifecycle and resource rules on the engine against what their ESLint-plugin rules report for
//! the same files. Each folder under `fixtures/typescript-runtime-rules` is named after its rule; the expected rows
//! come from `parity/typescript-lint-expected.mts <list> <out> <rules> <options>` over all of them, with the options of
//! `OPTIONS` for the rules that take any; the engine gets them as the settings that follow the paths on a line.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

/// The rules that take options, and the setting the engine gets for each: the ESLint rules run with the same options,
/// `{"no-sequential-independent-reads":[{"orms":["prisma","typeorm","drizzle"],"opensTransactions":false}]}`.
const OPTIONS: [(&str, &str); 1] = [(
    "no-sequential-independent-reads",
    "orms=[\"prisma\",\"typeorm\",\"drizzle\"]",
)];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn runtime_rules_report_what_the_eslint_rules_report() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-runtime-rules");
    let rules = names_in(&fixtures);
    let mut lines = Vec::new();
    for rule in &rules {
        let setting = OPTIONS
            .iter()
            .find(|(named, _)| named == rule)
            .map(|(named, setting)| format!("\t{named}.{setting}"))
            .unwrap_or_default();
        lines.extend(
            names_in(&fixtures.join(rule))
                .into_iter()
                .map(|name| format!("{}\t{rule}/{name}{setting}", fixtures.join(rule).join(&name).display())),
        );
    }
    let list = std::env::temp_dir().join(format!("nitpicker-engine-runtime-rules-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &rules.join(","), "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let expected: Vec<Row> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-runtime-rules.json")).expect("expected"),
    )
    .expect("json");
    let reporting: std::collections::BTreeSet<String> = expected
        .iter()
        .filter_map(|row| row[1].as_str())
        .map(|rule| rule.trim_start_matches("nitpicker/").to_string())
        .collect();
    assert_eq!(sorted(found), sorted(expected));
    assert_eq!(
        reporting.into_iter().collect::<Vec<_>>(),
        rules,
        "every rule reports in the fixtures"
    );
}
