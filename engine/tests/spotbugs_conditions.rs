use std::path::Path;
use std::process::Command;

fn rows(case: &str, rule: &str) -> Vec<(u64, String, String, u64)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-conditions");
    let out = std::env::temp_dir().join(format!("nitpicker-{case}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root)
        .args(["--format", "legacy", "--rules", "_SpotBugs", "--spotbugs-exact", "--spotbugs-only", rule, "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    std::fs::remove_file(out).unwrap();
    let mut rows = Vec::new();
    for finding in report["findings"].as_array().unwrap() {
        let file = Path::new(finding["file"].as_str().unwrap());
        assert_eq!(file.file_name().unwrap().to_str().unwrap(), format!("{case}.java"));
        let label = finding["arguments"][0].as_str().unwrap();
        assert_eq!(finding["symbol"], format!("function:{label}"));
        assert_eq!(finding["arguments"], serde_json::json!([label]));
        assert_eq!(finding["rule"], rule);
        rows.push((
            finding["line"].as_u64().unwrap(),
            label.to_owned(),
            finding["message"].as_str().unwrap().to_owned(),
            finding["priority"].as_u64().unwrap(),
        ));
    }
    rows.sort();
    rows
}

#[test]
fn wrong_loop_counter() {
    let expected = [
        (3, "Loops.count(int, int, int[])"),
        (9, "Loops.array(int, int[])"),
        (16, "Loops.down(int)"),
        (47, "Loops.adjacent(int)"),
        (57, "Loops.prior(int)"),
    ].map(|(line, label)| {
        let message = format!("Complicated, subtle or wrong increment in for-loop {label}");
        (line, label.to_owned(), message, 2)
    });
    assert_eq!(rows("Loops", "QF_QUESTIONABLE_FOR_LOOP"), expected);
}

#[test]
fn boolean_assignments_in_conditions() {
    let row = |line, label: &str| {
        let message = format!("{label} assigns boolean literal in boolean expression");
        (line, label.to_owned(), message, 1)
    };
    let mut expected = [5, 6, 7, 8, 9, 10, 11, 21, 22, 25]
        .map(|line| row(line, "Flags.test(boolean, boolean, int)"))
        .to_vec();
    expected.push(row(31, "Flags.repeat(boolean)"));
    expected.push(row(35, "Flags.nested(boolean, boolean)"));
    expected.push(row(38, "Flags.nested(boolean, boolean)"));
    assert_eq!(rows("Flags", "QBA_QUESTIONABLE_BOOLEAN_ASSIGNMENT"), expected);
}
