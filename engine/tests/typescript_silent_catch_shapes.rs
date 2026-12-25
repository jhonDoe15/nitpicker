//! Design tests for no-silent-catch: the same swallowed failure written in other ways, and the catches that look like
//! one but handle or expect the failure. Each fixture marks every catch that must be reported with `// swallowed`.
use std::path::Path;
use std::process::Command;

const MARK: &str = "// swallowed";

/// The reported and the marked lines of one fixture file.
fn judged(file: &str) -> (Vec<u64>, Vec<u64>) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/silent-catch-shapes")
        .join(file);
    let list = std::env::temp_dir().join(format!(
        "nitpicker-silent-catch-{}-{file}.tsv",
        std::process::id()
    ));
    std::fs::write(&list, format!("{}\tsrc/{file}", path.display())).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--format",
            "legacy",
            "--rules",
            "no-silent-catch",
            "--files",
        ])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let rows: Vec<Vec<serde_json::Value>> = serde_json::from_slice(&output.stdout).expect("json");
    let mut reported: Vec<u64> = rows
        .iter()
        .map(|row| row[2].as_u64().expect("line"))
        .collect();
    reported.sort_unstable();
    let source = std::fs::read_to_string(path).expect("fixture");
    let marked = (1..)
        .zip(source.lines())
        .filter(|(_, text)| text.contains(MARK))
        .map(|(line, _)| line)
        .collect();
    (reported, marked)
}

fn assert_marked(file: &str) {
    let (reported, marked) = judged(file);
    assert_eq!(reported, marked, "{file}");
}

/// A parse of text the code already holds answers "not valid" with a default. Reading the text in the same `try`, or
/// doing more work there, hides other failures and stays reported.
#[test]
fn a_parse_that_answers_with_a_default_is_silent() {
    assert_marked("parse.ts");
}

/// A second source, a recovery call, a list of failures or a failure listener handles the failure. A default factory,
/// a helper that only logs and a call that says nothing about failing do not.
#[test]
fn a_failure_that_is_recovered_or_collected_is_silent() {
    assert_marked("recovered.ts");
}

/// Computed members, debuggers, lists a catch makes and helpers of many shapes are judged alike in both linters.
#[test]
fn rarer_shapes_are_judged_like_the_common_ones() {
    assert_marked("branches.ts");
}

/// A `get...` call that is returned or awaited asks a second source, unless it only reads a field or a constant. Ending
/// another object's connection or request, and calling what throws, handle the failure too.
#[test]
fn a_getter_that_asks_again_and_a_recovery_on_another_object_are_silent() {
    assert_marked("second-source.ts");
}

/// A loop that runs until the last statement of the `try` flips its flag tries again. A loop that serves on, one the
/// catch leaves and one whose flag never flips lose the failure.
#[test]
fn a_loop_that_tries_again_until_it_succeeds_is_silent() {
    assert_marked("retry-loops.ts");
}

/// A constant named for a failure is a failure result. One that says there was none is a default.
#[test]
fn a_returned_failure_constant_is_silent() {
    assert_marked("failure-constants.ts");
}

/// The caught value may go through locals, conversions and checks of its shape: when all of it ends in a log, it is
/// swallowed. Returned, stored, sent on or told apart by kind, it is not.
#[test]
fn a_caught_value_that_only_reaches_a_log_is_reported() {
    assert_marked("only-logged.ts");
}

/// A helper in the same file is judged by its body, one out of sight by its name.
#[test]
fn a_helper_that_only_logs_is_a_log() {
    assert_marked("log-helpers.ts");
}

#[test]
fn every_form_of_a_logger_is_a_log() {
    assert_marked("logger-forms.ts");
}

/// An empty collection or an object that holds nothing but empty values is a default like `[]` and `{}`.
#[test]
fn a_default_in_disguise_is_reported() {
    assert_marked("disguised-defaults.ts");
}

/// A value that is kept in something the catch did not make, told apart by a flag, or handed on by a helper is not
/// only logged. A formatter inside a log call and a logger under another spelling are.
#[test]
fn what_a_catch_does_not_own_is_not_a_log() {
    assert_marked("fetched-and-flags.ts");
}

/// A failure answer right after the `try` tells the caller, so an empty or log-only catch before it is not silent. A
/// default, a success and a failure that comes only later or only sometimes are still swallowed.
#[test]
fn a_failure_answer_after_the_try_is_silent() {
    assert_marked("failure-after.ts");
}
