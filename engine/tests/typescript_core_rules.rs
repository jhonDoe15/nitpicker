//! ESLint's no-dupe-args, no-octal, no-restricted-syntax and preserve-caught-error on the engine against what oxlint
//! reports when it runs ESLint's rules as a JS plugin, as nitpicker ran them. The expected rows come from
//! `parity/typescript-core-rules-expected.mts tests/fixtures/typescript-core-rules <out>`; the fixture's
//! options.json gives the options, which the engine gets as one setting per rule on each file's line. A legacy octal
//! literal is a syntax error to typescript-estree in every file, so the engine hands such a file back and oxlint's
//! rows for it stay with the JS rules.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: [&str; 4] = [
    "no-dupe-args",
    "no-octal",
    "no-restricted-syntax",
    "preserve-caught-error",
];
const FINDING_CELLS: usize = 7;

fn sorted(rows: Vec<Row>) -> Vec<Row> {
    let mut rows: Vec<Row> = rows
        .into_iter()
        .map(|row| row.into_iter().take(FINDING_CELLS).collect())
        .collect();
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn listed(fixtures: &Path) -> Vec<String> {
    let options: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(fixtures.join("options.json")).expect("options")).expect("json");
    let mut names: Vec<String> = std::fs::read_dir(fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|name| name != "options.json")
        .collect();
    names.sort();
    names
        .iter()
        .map(|name| {
            let rules = options
                .get(name)
                .or_else(|| options.get("default"))
                .and_then(|rules| rules.as_object())
                .expect("rules");
            let settings: Vec<String> = rules
                .iter()
                .map(|(rule, given)| format!("eslint/{rule}.options={given}"))
                .collect();
            format!("{}\t{name}\t{}", fixtures.join(name).display(), settings.join("\t"))
        })
        .collect()
}

#[test]
fn core_rules_report_what_oxlint_reports_with_the_eslint_rules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-core-rules");
    let list = std::env::temp_dir().join(format!("nitpicker-engine-core-rules-{}.tsv", std::process::id()));
    std::fs::write(&list, listed(&fixtures).join("\n")).expect("list");
    let rules: Vec<String> = RULES.iter().map(|rule| format!("eslint/{rule}")).collect();
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &rules.join(","), "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let (handed, found): (Vec<Row>, Vec<Row>) = lint_rows::rows(&output.stdout)
        .into_iter()
        .partition(|row| row[1] == "!parse");
    let handed: Vec<&str> = handed.iter().filter_map(|row| row[0].as_str()).collect();
    let text = std::fs::read_to_string(root.join("expected").join("typescript-core-rules.json")).expect("expected");
    let expected: Vec<Row> = serde_json::from_str(&text).expect("json");
    let (kept, expected): (Vec<Row>, Vec<Row>) = expected.into_iter().partition(|row| row[0] == "octal.cjs");
    let reporting: std::collections::BTreeSet<String> = expected
        .iter()
        .filter_map(|row| row[1].as_str())
        .map(str::to_string)
        .collect();
    assert_eq!(handed, ["octal.cjs"]);
    assert!(kept.iter().any(|row| row[1] == "no-octal"));
    assert_eq!(sorted(found), sorted(expected));
    assert_eq!(
        reporting.len(),
        RULES.len() - 1,
        "the other rules report in the fixtures"
    );
}
