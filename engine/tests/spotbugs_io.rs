use std::path::Path;
use std::process::Command;

fn rows(case: &str, patterns: &str, label: &str) -> Vec<(u64, String, String, u64)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-io");
    let out = std::env::temp_dir().join(format!("nitpicker-{case}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root)
        .args([
            "--rules",
            "_SpotBugs",
            "--spotbugs-exact",
            "--spotbugs-only",
            patterns,
            "--out",
        ])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    std::fs::remove_file(out).unwrap();
    let mut rows = Vec::new();
    for finding in report["findings"].as_array().unwrap() {
        let file = Path::new(finding["file"].as_str().unwrap());
        if file.file_name().unwrap().to_str().unwrap() != format!("{case}.java") {
            continue;
        }
        assert_eq!(finding["data"]["symbol"], format!("function:{label}"));
        assert_eq!(finding["data"]["arguments"], serde_json::json!([label]));
        rows.push((
            finding["line"].as_u64().unwrap(),
            finding["rule"].as_str().unwrap().to_owned(),
            finding["message"].as_str().unwrap().to_owned(),
            finding["data"]["priority"].as_u64().unwrap(),
        ));
    }
    rows.sort();
    rows
}

#[test]
fn appending_an_object_stream() {
    let rule = "IO_APPENDING_TO_OBJECT_OUTPUT_STREAM";
    let label = "Append.write(String, File, boolean)";
    let message = format!("Doomed attempt to append to an object output stream in {label}");
    let expected = [4, 5, 6, 10, 18].map(|line| (line, rule.to_owned(), message.clone(), 1));
    assert_eq!(rows("Append", rule, label), expected);
}

#[test]
fn jdbc_indices_start_at_one() {
    let result = "SQL_BAD_RESULTSET_ACCESS";
    let parameter = "SQL_BAD_PREPARED_STATEMENT_ACCESS";
    let label = "Jdbc.access(ResultSet, PreparedStatement, CallableStatement)";
    let column = format!("{label} attempts to access a result set field with index 0");
    let binding = format!("{label} attempts to access a prepared statement parameter with index 0");
    let expected = [
        (4, result.to_owned(), column.clone(), 1),
        (5, result.to_owned(), column.clone(), 1),
        (6, result.to_owned(), column.clone(), 1),
        (7, parameter.to_owned(), binding.clone(), 1),
        (9, result.to_owned(), column.clone(), 1),
        (10, parameter.to_owned(), binding.clone(), 1),
        (23, result.to_owned(), column.clone(), 2),
        (24, parameter.to_owned(), binding, 2),
        (27, result.to_owned(), column, 2),
    ];
    assert_eq!(rows("Jdbc", &format!("{result},{parameter}"), label), expected);
}

#[test]
fn anonymous_subclass_is_not_appending() {
    let rule = "IO_APPENDING_TO_OBJECT_OUTPUT_STREAM";
    let label = "Anonymous.write(File)";
    let message = format!("Doomed attempt to append to an object output stream in {label}");
    assert_eq!(rows("Anonymous", rule, label), [(5, rule.to_owned(), message, 1)]);
}

#[test]
fn subclass_constructor_appending() {
    let rule = "IO_APPENDING_TO_OBJECT_OUTPUT_STREAM";
    let label = "new Derived(File)";
    let message = format!("Doomed attempt to append to an object output stream in {label}");
    assert_eq!(rows("Derived", rule, label), [(4, rule.to_owned(), message, 1)]);
}

#[test]
fn postfix_increment_index() {
    let rule = "SQL_BAD_RESULTSET_ACCESS";
    let label = "Postfix.access(ResultSet)";
    let message = format!("{label} attempts to access a result set field with index 0");
    assert_eq!(rows("Postfix", rule, label), [(5, rule.to_owned(), message, 1)]);
}
