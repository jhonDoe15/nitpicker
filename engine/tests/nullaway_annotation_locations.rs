//! JSpecifyUnrecognizedAnnotationLocation on the engine: the rows NullAway 0.14.2 reports with
//! `-Xep:JSpecifyUnrecognizedAnnotationLocation:WARN` on the fixture folder (`expected/nullaway-locations.json`), each
//! as many times as Error Prone reports it, and nothing while the check is not selected.
use std::path::{Path, PathBuf};
use std::process::Command;

const CHECK: &str = "JSpecifyUnrecognizedAnnotationLocation";

type Row = (String, u64, u64, String);

fn fixture() -> PathBuf {
    folder("nullaway-locations")
}

fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

fn report(selected: bool) -> serde_json::Value {
    report_on(&fixture(), selected)
}

fn report_on(source: &Path, selected: bool) -> serde_json::Value {
    let name = source.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let out = std::env::temp_dir().join(format!("nitpicker-engine-locations-{}-{name}-{selected}.json", std::process::id()));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(["--format", "legacy"]).arg(source).args(["--rules", "_ErrorProne", "--out"]).arg(&out);
    if selected {
        command.args(["--errorprone-only", CHECK]);
    }
    assert!(command.status().expect("engine runs").success());
    let report = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    report
}

#[test]
fn reports_each_row_null_away_reports_as_often_as_it_does() {
    let prefix = format!("{}/", fixture().display());
    let mut found: Vec<Row> = report(true)["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == CHECK)
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let message = finding["message"].as_str().expect("message").to_string();
            (file.strip_prefix(&prefix).unwrap_or(file).to_string(), finding["line"].as_u64().expect("line"), finding["column"].as_u64().expect("column"), message)
        })
        .collect();
    found.sort();
    let expected = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("expected").join("nullaway-locations.json");
    let mut expected: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(expected).expect("expected")).expect("rows");
    expected.sort();
    assert_eq!(expected.len(), 149);
    assert_eq!(found, expected);
}

#[test]
fn stays_silent_unless_selected() {
    let report = report(false);
    let findings = report["findings"].as_array().expect("findings");
    assert!(!findings.is_empty());
    assert!(findings.iter().all(|finding| finding["rule"] != CHECK), "reported without being selected");
}

/// Shapes whose javac tree the grammar does not show go back to Error Prone: `var` in a for-each, a qualified variable
/// arity type with annotations before `...`, and annotations in brackets after a variable's name.
#[test]
fn hands_back_the_files_it_cannot_read_as_javac_does() {
    let source = folder("nullaway-locations-handed");
    let report = report_on(&source, true);
    let mut handed: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|row| row["rule"] == "_HandBack" && row["message"].as_str().is_some_and(|checks| checks.split(',').any(|check| check == CHECK)))
        .filter_map(|row| Path::new(row["file"].as_str()?).file_name()?.to_str().map(str::to_string))
        .collect();
    handed.sort();
    assert_eq!(handed, ["Brackets.java", "ForEachVar.java", "Spread.java"]);
}
