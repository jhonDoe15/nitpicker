//! Which collections `UnboundedCollectionField` counts as growing for the life of the process.
use std::path::Path;
use std::process::Command;

fn locations(rule: &str, fixture: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-growth-{fixture}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(root.join("fixtures/own-rule-fp").join(fixture))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(root.join("rules/all.json"))
        .args(["--xpath-only", rule])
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
            let name = Path::new(finding["file"].as_str().expect("file")).file_name().expect("name").to_string_lossy();
            format!("{name}:{}", finding["line"].as_u64().expect("line"))
        })
        .collect();
    found.sort_unstable();
    found
}

/// An entry that `compute` or `computeIfPresent` can drop, and a key that only code can add, don't grow. A static
/// field lives as long as the process whatever its class is, and a cache built without a limit is a plain map.
#[test]
fn a_collection_grows_when_input_adds_keys_and_nothing_drops_them() {
    let expected = [
        "Caches.java:10",
        "Caches.java:11",
        "Rooms.java:15",
        "Rooms.java:16",
        "Shared.java:10",
        "Shared.java:11",
        "Shared.java:12",
    ];
    assert_eq!(locations("UnboundedCollectionField", "growing"), expected);
}
