//! The readable spacing and Effect rules on fixtures, against what their ESLint-plugin rules report for the same
//! files, fixes included. Each policy variant of `expected/typescript-idiom-rules.settings.tsv` lists every fixture
//! with the settings the plugin computes for it (whether the file uses the `effect` library); the expected rows of
//! each variant come from running the JavaScript rules with that variant's libraries on the fixture folder.
mod lint_rows;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "require-readable-spacing,effect-no-manual-error-tag,effect-no-manual-tag-comparison,effect-no-manual-tagged-construction,effect-no-service-constructor-imports,effect-prefer-match";

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn trimmed(mut row: Row) -> Row {
    while row.last().is_some_and(serde_json::Value::is_null) {
        row.pop();
    }
    row
}

fn variants(root: &Path) -> BTreeMap<String, Vec<String>> {
    let fixtures = root.join("fixtures").join("typescript-idiom-rules");
    let settings =
        std::fs::read_to_string(root.join("expected").join("typescript-idiom-rules.settings.tsv")).expect("settings");
    let mut variants: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in settings.lines().filter(|line| !line.is_empty()) {
        let (variant, listed) = line.split_once('\t').expect("variant");
        let display = listed.split('\t').next().expect("display");
        variants
            .entry(variant.to_string())
            .or_default()
            .push(format!("{}\t{listed}", fixtures.join(display).display()));
    }
    variants
}

#[test]
fn idiom_rules_report_what_the_eslint_rules_report() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let expected: BTreeMap<String, Vec<Row>> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-idiom-rules.json")).expect("expected"),
    )
    .expect("json");
    let variants = variants(&root);
    assert_eq!(variants.keys().collect::<Vec<_>>(), expected.keys().collect::<Vec<_>>());
    for (variant, lines) in variants {
        let list = std::env::temp_dir().join(format!(
            "nitpicker-engine-idiom-rules-{variant}-{}.tsv",
            std::process::id()
        ));
        std::fs::write(&list, lines.join("\n")).expect("list");
        let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(["typescript-lint", "--rules", RULES, "--files"])
            .arg(&list)
            .output()
            .expect("engine runs");
        let _ = std::fs::remove_file(&list);
        assert!(output.status.success());
        let found: Vec<Row> = lint_rows::rows(&output.stdout).into_iter().map(trimmed).collect();
        let wanted: Vec<Row> = expected[&variant].iter().cloned().map(trimmed).collect();
        assert_eq!(sorted(found), sorted(wanted), "variant {variant}");
    }
    let reporting: std::collections::BTreeSet<&str> =
        expected.values().flatten().filter_map(|row| row[1].as_str()).collect();
    assert_eq!(
        reporting.len(),
        RULES.split(',').count(),
        "every rule reports in the fixtures"
    );
}
