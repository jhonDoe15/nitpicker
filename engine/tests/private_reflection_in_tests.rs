//! `ReflectionOnPrivateMemberInTest` over `fixtures/private-reflection`: only a constant name of a private member of
//! a source class, read or called from a test source, is reported.
use std::path::Path;
use std::process::Command;

#[test]
fn a_test_that_reaches_a_private_member_by_reflection_is_reported() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/private-reflection/src");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-private-reflection-{}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "ReflectionOnPrivateMemberInTest", "--main-roots"])
        .arg(source.join("main/java"))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    assert_eq!(lines, vec![11, 12, 13, 22]);
}
