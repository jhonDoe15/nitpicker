//! `BypassedCollaborator` (#5058) over `fixtures/bypassed`: the expected rows are written by hand from the files.
use std::path::Path;
use std::process::Command;

#[test]
fn only_a_class_that_bypasses_what_it_is_handed_is_reported() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bypassed");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-bypassed-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "BypassedCollaborator", "--out"])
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
    let expected: Vec<(String, u64)> = [
        ("Child.java", 11),
        ("Reported.java", 27),
        ("Reported.java", 32),
        ("Reported.java", 36),
        ("Reported.java", 40),
        ("Reported.java", 41),
        ("Reported.java", 45),
        ("Reported.java", 49),
        ("Reported.java", 53),
    ]
    .iter()
    .map(|(file, line)| (file.to_string(), *line))
    .collect();
    assert_eq!(found, expected);
}
