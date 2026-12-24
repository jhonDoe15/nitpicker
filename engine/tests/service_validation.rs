//! `ServiceConstraintsNotValidated` (#5012) over `fixtures/servicevalidation`.
use std::path::Path;
use std::process::Command;

fn lines(files: &[&str]) -> Vec<(String, u64)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/servicevalidation");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-service-{}-{}.json",
        std::process::id(),
        files.len()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .args(files.iter().map(|file| fixtures.join(file)))
        .args(["--rules", "ServiceConstraintsNotValidated", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut found: Vec<(String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"]
                .as_str()
                .expect("file")
                .rsplit(['/', '\\'])
                .next()
                .expect("name");
            (file.to_string(), finding["line"].as_u64().expect("line"))
        })
        .collect();
    found.sort();
    found
}

#[test]
fn only_a_constraint_nothing_validates_is_reported() {
    let expected: Vec<(String, u64)> = [8, 13, 20]
        .iter()
        .map(|line| ("Reported.java".to_string(), *line))
        .collect();
    assert_eq!(lines(&["Reported.java", "Kept.java", "Shell.java"]), expected);
    assert_eq!(lines(&["Reported.java", "Setup.java"]), Vec::new());
}
