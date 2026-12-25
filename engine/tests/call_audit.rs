//! `--audit-calls` over `fixtures/call-audit`: the engine's resolved method for each call against the invoke
//! instructions javac wrote into `fixtures/call-audit-classes` (compiled with `javac --release 17` over `call-audit`
//! and `call-audit-context`, the latter not given to the engine, so a call to `Helper` stays unresolved).
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

#[test]
fn calls_match_javacs_instructions_except_the_one_to_a_class_the_engine_was_not_given() {
    let out = std::env::temp_dir().join(format!("nitpicker-engine-call-audit-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(fixtures().join("call-audit"))
        .arg("--audit-calls")
        .arg(fixtures().join("call-audit-classes"))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let rows: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|row| row["rule"] == "_CallAudit")
        .map(|row| {
            (
                row["line"].as_u64().expect("line"),
                row["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, 40);
    assert!(rows[0].1.starts_with("unresolved: javac p.Helper.make()"), "{rows:?}");
    // The fixture's method invocations: counted by hand from Calls.java.
    let audit = &report["callAudit"];
    assert_eq!(audit["compared"], 16, "{audit}");
    assert_eq!(audit["differ"], 0, "{audit}");
    assert_eq!(audit["unresolved"], 1, "{audit}");
    assert_eq!(audit["unmatched"], 0, "{audit}");
}
