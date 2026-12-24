use std::path::Path;
use std::process::Command;

#[test]
fn a_container_image_with_no_fixed_version_is_reported() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-moving-image-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(root.join("fixtures/own-rule-fp/moving-image"))
        .args(["--rules", "_XPath", "--xpath-only", "MovingImageInTest", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(root.join("rules/all.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut found: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let name = Path::new(finding["file"].as_str().expect("file")).file_name().expect("name");
            format!("{}:{}", name.to_string_lossy(), finding["line"])
        })
        .collect();
    found.sort_unstable();
    let expected = [5, 6, 7, 9, 10, 13, 14, 15, 16].map(|line| format!("Moving.java:{line}"));
    let mut expected = expected.to_vec();
    expected.sort_unstable();
    assert_eq!(found, expected);
}
