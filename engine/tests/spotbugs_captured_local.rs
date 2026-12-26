//! A local captured by an anonymous class is read from the synthetic field `val$<name>`, so a bad comparison of it
//! is placed at that member; a lambda keeps the variable.
use std::process::Command;

#[test]
fn bad_comparison_of_a_captured_local_is_placed_at_its_synthetic_field() {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-captured-local-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let java = "package p;\npublic class A {\n    public Runnable anonymous(byte b) {\n        return new Runnable() { public void run() { int x = (b << 8) | b; if (b == 200) x++; } };\n    }\n    public Runnable lambda(byte b) {\n        return () -> { if (b == 200) System.out.println(); };\n    }\n}\n";
    std::fs::write(dir.join("A.java"), java).expect("write java");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut places: Vec<(u64, &str)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("INT_BAD_COMPARISON_WITH_SIGNED_BYTE"))
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["data"]["symbol"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    places.sort_unstable();
    assert_eq!(places.len(), 2, "{places:?}");
    assert!(places[0].1.starts_with("member:p.A$1.val$b"), "{places:?}");
    assert!(places[1].1.starts_with("variable:"), "{places:?}");
}
