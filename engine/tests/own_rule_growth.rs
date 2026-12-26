//! Which collections `UnboundedCollectionField` counts as growing for the life of the process.
use std::path::Path;
use std::process::Command;

fn locations(rule: &str, fixture: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-growth-{fixture}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root.join("fixtures/own-rule-fp").join(fixture))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(root.join("rules/all.json"))
        .args(["--xpath-only", rule])
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut found: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let name = Path::new(finding["file"].as_str().expect("file"))
                .file_name()
                .expect("name")
                .to_string_lossy();
            format!("{name}:{}", finding["line"].as_u64().expect("line"))
        })
        .collect();
    found.sort_unstable();
    found
}

/// Nothing here shows that the keys keep changing: every one is a plain parameter, a class or a constant. The cases
/// that must be reported are in `growing_collections`.
#[test]
fn a_key_of_unknown_origin_is_not_reported() {
    assert_eq!(locations("UnboundedCollectionField", "growing"), Vec::<String>::new());
}
