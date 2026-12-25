//! `test-rules` runs the `examples` of rule files: `tests/fixtures/custom-rules/examples/passing` holds rules whose
//! examples hold, `failing` rules whose examples do not, with the lines `expected.txt` lists.
use std::process::{Command, Output};

fn test_rules(paths: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("test-rules")
        .args(paths)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("engine")
}

#[test]
fn examples_that_hold_pass() {
    let output = test_rules(&["tests/fixtures/custom-rules/examples/passing"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert!(
        String::from_utf8_lossy(&output.stderr).ends_with("11 examples, 0 failed\n"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn each_failing_example_is_one_line_naming_file_rule_and_example() {
    let output = test_rules(&["tests/fixtures/custom-rules/examples/failing"]);
    let expected = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/custom-rules/examples/expected.txt"
    ))
    .expect("expected");
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn the_examples_of_the_valid_fixtures_hold() {
    let output = test_rules(&["tests/fixtures/custom-rules/valid"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn a_rule_file_with_a_problem_stops_before_any_example() {
    let output = test_rules(&["tests/fixtures/custom-rules/broken/unknown-kind.yaml"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("unknown-kind.yaml:5:9: `CallExpresion` is no ESTree"));
    assert_eq!(output.status.code(), Some(2));
}
