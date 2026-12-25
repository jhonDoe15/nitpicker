//! The cookbook of custom rules in `docs/custom-rules/cookbook` and the example plugin rules in
//! `docs/custom-rules/plugins` load and their examples hold, the plugin rules run through their committed plugins.
use std::process::Command;

fn engine(command: &str) -> std::process::Output {
    let docs = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/custom-rules");
    let folders = [format!("{docs}/cookbook"), format!("{docs}/plugins")];
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(command)
        .args(folders)
        .output()
        .expect("engine")
}

#[test]
fn the_cookbook_and_plugin_rules_load() {
    let output = engine("check-rules");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("max-early-returns: plugin ") && stderr.contains("max-use-state: plugin "),
        "{stderr}"
    );
}

#[test]
fn the_cookbook_and_plugin_examples_hold() {
    let output = engine("test-rules");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
