//! `check-rules` reads the rule files of `tests/fixtures/custom-rules/`: every file in `valid/` loads, and every file in `broken/`
//! gives the problems listed in `expected.txt`, one per line as `file:line:column: message`.
use std::process::{Command, Output};

fn check(paths: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg("check-rules").args(paths).current_dir(env!("CARGO_MANIFEST_DIR")).output().expect("engine")
}

#[test]
fn valid_rules_load() {
    let output = check(&["tests/fixtures/custom-rules/valid"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stderr), "4 rules in 4 files, no problems\n");
}

#[test]
fn broken_rules_name_file_line_and_key() {
    let output = check(&["tests/fixtures/custom-rules/broken"]);
    let expected = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/custom-rules/expected.txt")).expect("expected");
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn missing_path_is_a_problem() {
    let output = check(&["tests/fixtures/custom-rules/none"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "tests/fixtures/custom-rules/none:1:1: no such file or folder\n");
    assert_eq!(output.status.code(), Some(2));
}
