//! Runs the engine's `untested-round-trip` rule on fixtures, one case per file, with the fixtures folder as the
//! project root, and compares the findings with what the ESLint version of the rule reported for the same files from
//! that root. The folder has no tests, so every pair the engine finds is untested; each finding asks the caller about
//! its pair.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

#[test]
fn round_trip_rule_reports_what_the_eslint_rule_reports() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("typescript-round-trips");
    let mut names: Vec<String> = std::fs::read_dir(&fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let root = fixtures.display().to_string();
    let lines: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "{}\t{name}\tuntested-round-trip.root={root}",
                fixtures.join(name).display()
            )
        })
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-round-trips-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", "untested-round-trip", "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let rows: Vec<Row> = lint_rows::rows(&output.stdout);
    for row in &rows {
        let asked = &row[7][0];
        assert_eq!(asked[0], "untested-pair");
        let pair: Vec<String> = serde_json::from_str(asked[1].as_str().expect("value")).expect("pair");
        assert_eq!(pair[0], root);
        assert!(row[4].as_str().expect("message").contains(&format!("{} and ", pair[1])));
    }
    let found = sorted(rows.into_iter().map(|row| row[..7].to_vec()).collect());
    let expected_file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("typescript-round-trips.json");
    let expected: Vec<Row> =
        sorted(serde_json::from_str(&std::fs::read_to_string(expected_file).expect("rows")).expect("json"));
    assert!(!expected.is_empty());
    assert_eq!(found, expected);
}
