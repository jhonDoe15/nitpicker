//! Rare inputs of the test-code checks MissingFail, TruthAssertExpected, MutableGuiceModule and StaticMockMember: the
//! rows Error Prone 2.50.0 reports on `fixtures/errorprone-test-checks` (`expected/errorprone-test-checks.json`), and
//! the files the engine leaves to Error Prone because a name there may mean a pattern variable or a field, or a method
//! reference may name a static or an instance method.
use std::path::Path;
use std::process::Command;

const CHECKS: [&str; 4] = ["MissingFail", "TruthAssertExpected", "MutableGuiceModule", "StaticMockMember"];

type Row = (String, u64, u64, String, String);

fn report() -> serde_json::Value {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("errorprone-test-checks");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-test-checks-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    report
}

fn relative(finding: &serde_json::Value) -> String {
    let file = finding["file"].as_str().expect("file");
    file[file.find("errorprone-test-checks/").expect("under the fixture folder") + "errorprone-test-checks/".len()..].to_string()
}

#[test]
fn test_checks_match_error_prone_and_hand_back_unsure_names() {
    let report = report();
    let findings = report["findings"].as_array().expect("findings");
    let mut handed: Vec<(String, String)> = findings
        .iter()
        .filter(|finding| finding["rule"] == "_HandBack")
        .flat_map(|finding| {
            let file = relative(finding);
            finding["message"].as_str().expect("checks").split(',').map(move |check| (file.clone(), check.to_string())).collect::<Vec<_>>()
        })
        .filter(|(_, check)| CHECKS.contains(&check.as_str()))
        .collect();
    handed.sort();
    let wanted = [
        ("probes/GuicePatternFields.java", "MutableGuiceModule"),
        ("probes/MixedLogReferences.java", "MissingFail"),
        ("probes/MockPatternFields.java", "StaticMockMember"),
        ("probes/PatternOrField.java", "MissingFail"),
    ];
    assert_eq!(handed, wanted.map(|(file, check)| (file.to_string(), check.to_string())));
    let mut rows: Vec<Row> = findings
        .iter()
        .filter(|finding| finding["rule"].as_str().is_some_and(|rule| CHECKS.contains(&rule)))
        .map(|finding| {
            let rule = finding["rule"].as_str().expect("rule").to_string();
            let message = finding["message"].as_str().expect("message").trim_start_matches(&format!("[{rule}] ")).to_string();
            (relative(finding), finding["line"].as_u64().expect("line"), finding["column"].as_u64().expect("column"), rule, message)
        })
        .filter(|row| !handed.contains(&(row.0.clone(), row.3.clone())))
        .collect();
    rows.sort();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("expected").join("errorprone-test-checks.json");
    let expected: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(path).expect("expected")).expect("rows");
    let mut expected: Vec<Row> = expected.into_iter().filter(|row| !handed.contains(&(row.0.clone(), row.3.clone()))).collect();
    expected.sort();
    assert_eq!(rows.len(), 12);
    assert_eq!(rows, expected);
}
