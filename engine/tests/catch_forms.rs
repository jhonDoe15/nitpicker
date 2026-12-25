//! Design tests for CatchOnlyLogsOrReturnsDefault: the same swallowed failure written in other ways, and the catches
//! that look like one but recover from the failure, keep it or expect it. Each fixture marks every catch that must be
//! reported with `// swallowed`.
use std::path::Path;
use std::process::Command;

const RULE: &str = "CatchOnlyLogsOrReturnsDefault";
const MARK: &str = "// swallowed";

fn assert_marked(file: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let folder = root.join("fixtures/catch-forms");
    let out = std::env::temp_dir().join(format!("nitpicker-catch-forms-{}-{file}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&folder)
        .args(["--rules", "_XPath", "--xpath-only", RULE, "--xpath-rules"])
        .arg(root.join("rules/all.json"))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut reported: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["file"]
                .as_str()
                .is_some_and(|name| name.ends_with(&format!("/{file}")))
        })
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    reported.sort_unstable();
    let source = std::fs::read_to_string(folder.join("p").join(file)).expect("fixture");
    let marked: Vec<u64> = (1..)
        .zip(source.lines())
        .filter(|(_, text)| text.contains(MARK))
        .map(|(line, _)| line)
        .collect();
    assert_eq!(reported, marked, "{file}");
}

/// A value taken from a second source, a list of failures, a failure constant or a failure listener handles the
/// failure. A default, a success constant and a call that says nothing about failing do not.
#[test]
fn a_failure_that_is_recovered_or_kept_is_silent() {
    assert_marked("Recovered.java");
}

/// A missing file, a folder that is already there, a number check and an optional class are answers, as long as the
/// `try` does nothing else.
#[test]
fn an_expected_answer_is_silent() {
    assert_marked("Expected.java");
}

/// The exception may go through locals, text and a check of its message: when all of it ends in a log, it is
/// swallowed. Returned, stored, sent on or told apart by class, it is not.
#[test]
fn an_exception_that_only_reaches_a_log_is_reported() {
    assert_marked("OnlyLogged.java");
}

/// A helper of the same class is judged by its body, one out of sight by its name.
#[test]
fn a_helper_that_only_logs_is_a_log() {
    assert_marked("LogHelpers.java");
}

#[test]
fn commons_logging_and_a_generated_logger_are_logs() {
    assert_marked("OtherLoggers.java");
}

/// A value kept in something the catch did not make, or handed on by a helper, is not swallowed. A list or writer of
/// the catch's own, an empty factory and a root cause on its way to a log are.
#[test]
fn what_a_catch_does_not_own_is_not_a_log() {
    assert_marked("ReviewFixes.java");
}

/// A `get...` call with arguments that is returned or kept asks a second source, and so does one kept in a local first.
/// Ending another object's connection and calling what throws handle the failure. A plain getter does not.
#[test]
fn a_getter_that_asks_again_and_a_recovery_on_another_object_are_silent() {
    assert_marked("SecondSource.java");
}

/// A loop that runs until the last statement of the `try` flips its flag tries again, so nothing is swallowed. A loop
/// that serves on, one the catch leaves and one the catch ends by itself lose the failure.
#[test]
fn a_loop_that_tries_again_until_it_succeeds_is_silent() {
    assert_marked("RetryLoops.java");
}

/// A lookup that answers "absent" for a key of the wrong type follows the collection contract. A lone null check, a
/// wider type, a cast of the answer and work that is not a lookup stay reported.
#[test]
fn a_collection_probe_of_the_wrong_type_is_silent() {
    assert_marked("Probes.java");
}
