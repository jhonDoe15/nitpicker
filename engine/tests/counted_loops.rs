//! `IoCallInLoop` on the source of counted page walks and worker loops.
use std::path::Path;
use std::process::Command;

/// A walk over counted pages and a worker that stops from its body are not reported; each line marked `// loud` is.
#[test]
fn counted_pages_and_guarded_workers_are_quiet_in_source() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixture = tests.join("fixtures/own-rule-fp/counted-loops");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("counted-loops.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&fixture)
        .args(["--rules", "_XPath", "--xpath-only", "IoCallInLoop", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(tests.join("rules/all.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let findings = report["findings"].as_array().expect("findings").iter();
    let mut reported: Vec<u64> = findings
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    reported.sort_unstable();
    let source = std::fs::read_to_string(fixture.join("p/CountedLoops.java")).expect("fixture");
    let loud = source
        .lines()
        .zip(1..)
        .filter(|(line, _)| line.ends_with("// loud"))
        .map(|(_, number)| number);
    assert_eq!(reported, loud.collect::<Vec<u64>>());
}
