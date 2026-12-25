//! A class declared straight in a constructor's body is a local class: its compiler-made constructor takes the
//! instance around it and the variables it captures, so findings in it name it like `new p.A$1Loc(A, Boolean)`.
use std::process::Command;

#[test]
fn local_class_in_constructor_is_named_with_its_captures() {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-local-in-constructor-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let java = "package p;\npublic class A {\n    A(Boolean a) {\n        class Loc {\n            Loc(Boolean b) { boolean same = b == a; }\n        }\n    }\n}\n";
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
    let messages: Vec<&str> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN"))
        .filter_map(|finding| finding["message"].as_str())
        .collect();
    assert_eq!(
        messages,
        ["Suspicious comparison of Boolean references in new p.A$1Loc(A, Boolean, Boolean)"]
    );
}
