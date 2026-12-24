//! `SpringSecurityShadowedMatcher` (#5014) over `fixtures/securitymatchers`.
use std::path::Path;
use std::process::Command;

fn lines() -> Vec<(String, u64)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/securitymatchers");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-matchers-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(fixtures)
        .args(["--rules", "SpringSecurityShadowedMatcher", "--out"])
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
fn only_rules_an_earlier_one_shadows_are_reported() {
    let expected: Vec<(String, u64)> = [10, 11, 18, 20, 26]
        .iter()
        .map(|line| ("Reported.java".to_string(), *line))
        .collect();
    assert_eq!(lines(), expected);
}
