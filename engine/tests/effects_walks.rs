//! A walk four private steps deep whose steps each pass a literal flag on to eight calls of the next step: the loop
//! that passes the flag that rules out the lookup is not reported, the loops that pass the flag that takes it or one of
//! their own are. Next to it, the shapes a literal must not rule out and a loop over a chain of entries the engine must
//! finish. `fixtures/effects/classes/walks` is `fixtures/effects/src/walks` compiled with
//! `javac -g -proc:none --release 21` against `stubs`.
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

/// The methods `IoCallInLoop` reports in the fixture module, from one run of the engine that the tests share.
fn reported() -> &'static [String] {
    static REPORTED: OnceLock<Vec<String>> = OnceLock::new();
    REPORTED.get_or_init(run)
}

/// Runs the engine on the fixture module.
fn run() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-walks");
    std::fs::create_dir_all(&folder).expect("work folder");
    let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
    let text = format!(
        "main {}\nclasspath {}\n",
        root.join("walks").display(),
        root.join("stubs").display()
    );
    std::fs::write(&input, text).expect("input");
    let _ = std::fs::remove_file(&output);
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "effects",
            "--input",
            input.to_str().expect("path"),
            "--output",
            output.to_str().expect("path"),
        ])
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
    assert!(
        !reported.iter().any(|method| method == "Canopy.sweepEach"),
        "{reported:?}"
    );
    assert!(
        reported.iter().any(|method| method == "Canopy.auditEach"),
        "{reported:?}"
    );
    assert!(
        reported.iter().any(|method| method == "Canopy.checkEach"),
        "{reported:?}"
    );
}

/// A literal that rules out one branch keeps the lookup two calls down the other branch, which a later round finds.
#[test]
fn a_lookup_past_the_branch_a_literal_rules_out_is_reported() {
    let reported = reported();
    assert!(
        reported.iter().any(|method| method == "Relay.stampEach"),
        "{reported:?}"
    );
}

/// A literal passed for a parameter that may be copied into the tested one first decides nothing, whether the method
/// tests it or passes it on.
#[test]
fn a_literal_for_a_parameter_the_tested_one_may_be_set_from_is_not_followed() {
    let reported = reported();
    assert!(reported.iter().any(|method| method == "Swap.testEach"), "{reported:?}");
    assert!(reported.iter().any(|method| method == "Swap.passEach"), "{reported:?}");
}

/// A loop whose next entry is the value of the one before still ends and reports the lookup it repeats.
#[test]
fn a_loop_over_a_chain_of_entries_is_reported() {
    let reported = reported();
    assert!(
        reported.iter().any(|method| method == "Chain.drainEach"),
        "{reported:?}"
    );
}
