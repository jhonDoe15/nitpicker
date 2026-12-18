use std::path::Path;
use std::process::Command;

fn rows(case: &str, patterns: &str, label: &str) -> Vec<(u64, String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-io");
    let out = std::env::temp_dir().join(format!("nitpicker-{case}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root)
        .args(["--format", "legacy", "--rules", "_SpotBugs", "--spotbugs-exact", "--spotbugs-only", patterns, "--out"])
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
        assert_eq!(finding["priority"], 1);
        assert_eq!(finding["symbol"], format!("function:{label}"));
        assert_eq!(finding["arguments"], serde_json::json!([label]));
        rows.push((
            finding["line"].as_u64().unwrap(),
            finding["rule"].as_str().unwrap().to_owned(),
            finding["message"].as_str().unwrap().to_owned(),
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
    let expected = [4, 5, 6, 10, 18].map(|line| (line, rule.to_owned(), message.clone()));
    assert_eq!(rows("Append", rule, label), expected);
}
