//! With `-XepDisableWarningsInGeneratedCode` (`--errorprone-quiet-generated`), the engine drops what Error Prone drops in
//! code under an annotation named `Generated`: rows of Error Prone 2.50.0 on the fixture with and without the flag.
mod handed;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, u64, String);

fn engine_rows(quiet: bool) -> (Vec<Row>, BTreeSet<(String, String)>) {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-generated");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-generated-{quiet}-{}.json",
        std::process::id()
    ));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg(&base).args(["--rules", "_ErrorProne", "--out"]).arg(&out);
    if quiet {
        command.arg("--errorprone-quiet-generated").arg("");
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", base.display());
    let mut rows = Vec::new();
    let handed = handed::handed_back(&report, &prefix);
    for finding in report["findings"].as_array().expect("findings") {
        let file = finding["file"].as_str().expect("file");
        let file = file.strip_prefix(&prefix).unwrap_or(file).to_string();
        let rule = finding["rule"].as_str().expect("rule").to_string();
        let message = finding["message"]
            .as_str()
            .expect("message")
            .lines()
            .next()
            .unwrap_or_default()
            .to_string();
        if !rule.starts_with('_') {
            rows.push((
                file,
                rule,
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
                message,
            ));
        }
    }
    (rows, handed)
}

fn compare(key: &str, quiet: bool) {
    let listed = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("expected")
            .join("errorprone-generated.json"),
    )
    .expect("expected");
    let all: serde_json::Value = serde_json::from_str(&listed).expect("json");
    let expected: Vec<Row> = serde_json::from_value(all[key].clone()).expect("rows");
    let (mut found, handed) = engine_rows(quiet);
    let kept = |row: &Row| !handed.contains(&(row.0.clone(), row.1.clone()));
    let mut expected: Vec<Row> = expected.into_iter().filter(kept).collect();
    found.retain(kept);
    found.sort();
    expected.sort();
    assert_eq!(found, expected);
}

#[test]
fn generated_code_is_quiet_with_the_flag() {
    compare("quiet", true);
}

#[test]
fn generated_code_reports_without_the_flag() {
    compare("loud", false);
}
