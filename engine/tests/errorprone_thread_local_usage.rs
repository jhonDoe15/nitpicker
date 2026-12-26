//! `ThreadLocalUsage` leaves an instance `ThreadLocal` field alone only on evidence the file shows (#4070): every
//! `set` inside a `try` whose `finally` clears it in the same method, or a class that owns its only instances. This
//! departs from Error Prone on purpose (see the known differences in docs/java-preset/error-prone-and-nullaway.md).
//! In `fixtures/errorprone-threadlocal-usage`, a trailing `// reported` comment marks each field still reported.
use std::path::Path;
use std::process::Command;

#[test]
fn thread_local_usage_spares_only_fields_cleared_after_every_set_or_on_single_instances() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone-threadlocal-usage");
    let out = std::env::temp_dir().join(format!("nitpicker-ep-threadlocal-usage-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args([
            "--rules",
            "_ErrorProne",
            "--errorprone-only",
            "ThreadLocalUsage",
            "--out",
        ])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let findings = report["findings"].as_array().expect("findings");
    let found: Vec<u64> = findings
        .iter()
        .filter(|finding| finding["rule"] == "ThreadLocalUsage")
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    let source = std::fs::read_to_string(root.join("e/Owners.java")).expect("fixture");
    let marked: Vec<u64> = source
        .lines()
        .zip(1..)
        .filter(|(line, _)| line.ends_with("// reported"))
        .map(|(_, number)| number)
        .collect();
    assert_eq!(found, marked);
}
