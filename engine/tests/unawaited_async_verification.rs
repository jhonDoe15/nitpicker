//! `UnawaitedAsyncVerificationInTest` over `fixtures/unawaited-async-verification`: only a verification at once of a
//! method the main sources call from nothing but work handed to another thread is reported.
use std::path::Path;
use std::process::Command;

#[test]
fn a_verification_that_does_not_wait_for_handed_over_work_is_reported() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let source = fixtures.join("unawaited-async-verification/src");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-unawaited-async-verification-{}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "UnawaitedAsyncVerificationInTest", "--main-roots"])
        .arg(source.join("main/java"))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let written = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&written).expect("json");
    let _ = std::fs::remove_file(&out);
    let findings = report["findings"].as_array().expect("findings");
    let lines: Vec<u64> = findings
        .iter()
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    assert_eq!(lines, vec![21, 22, 23]);
}
