//! The cookbook of custom rules in `docs/custom-rules/cookbook` loads and its examples hold.
use std::process::Command;

fn engine(command: &str) -> std::process::Output {
    let cookbook = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/custom-rules/cookbook");
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args([command, cookbook]).output().expect("engine")
}

#[test]
fn the_cookbook_rules_load() {
    let output = engine("check-rules");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn the_cookbook_examples_hold() {
    let output = engine("test-rules");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
}
