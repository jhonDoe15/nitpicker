//! A walk four private steps deep whose steps each pass a literal flag on to eight calls of the next step: the loop
//! that passes the flag that rules out the lookup is not reported, the loops that pass the flag that takes it or one of
//! their own are. `fixtures/effects/classes/walks` is `fixtures/effects/src/walks` compiled with
//! `javac -g -proc:none --release 21` against `stubs`.
use serde_json::Value;
use std::path::Path;
use std::process::Command;

/// The methods `IoCallInLoop` reports in the fixture module, from one run of the engine.
fn reported() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-walks");
    std::fs::create_dir_all(&folder).expect("work folder");
    let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
    let text = format!("main {}\nclasspath {}\n", root.join("walks").display(), root.join("stubs").display());
    std::fs::write(&input, text).expect("input");
    let _ = std::fs::remove_file(&output);
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["effects", "--input", input.to_str().expect("path"), "--output", output.to_str().expect("path")])
        .output()
        .expect("engine runs");
    // A failed run leaves no report, so reading it below fails with the engine's stderr.
    let report = std::fs::read_to_string(&output)
        .unwrap_or_else(|_| panic!("engine failed: {}", String::from_utf8_lossy(&run.stderr)));
    let report: Value = serde_json::from_str(&report).expect("json");
    let rows = report["violations"].as_array().expect("rows").iter();
    let io = rows.filter(|row| row["rule"] == "IoCallInLoop");
    io.filter_map(|row| row["method"].as_str().map(String::from)).collect()
}

#[test]
fn a_literal_passed_down_a_wide_walk_is_followed_and_a_lookup_it_takes_is_reported() {
    let reported = reported();
    assert!(!reported.iter().any(|method| method == "Canopy.sweepEach"), "{reported:?}");
    assert!(reported.iter().any(|method| method == "Canopy.auditEach"), "{reported:?}");
    assert!(reported.iter().any(|method| method == "Canopy.checkEach"), "{reported:?}");
}
