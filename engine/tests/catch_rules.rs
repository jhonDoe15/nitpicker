use std::path::Path;
use std::process::Command;

fn lines_of(rule: &str, fixture: &str) -> Vec<u64> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-{fixture}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(root.join("fixtures").join(fixture))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(root.join("rules").join("all.json"))
        .arg("--xpath-only")
        .arg(rule)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    report["findings"].as_array().expect("findings").iter().map(|finding| finding["line"].as_u64().expect("line")).collect()
}

/// A catch that only logs, prints or returns a default is reported on its `catch` line; a throw, a returned failure,
/// a use of the exception outside a log call, an error response, a fail or assert call, an exit, an empty catch, an
/// interrupt and a retry loop are not. PMD is not available here, so the expected lines
/// are written by hand from the fixture's comments.
#[test]
fn a_catch_that_only_logs_or_returns_a_default_is_reported() {
    assert_eq!(lines_of("CatchOnlyLogsOrReturnsDefault", "catches"), [19, 29, 39, 50, 60, 70, 181, 191]);
}
