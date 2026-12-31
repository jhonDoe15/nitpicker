//! A command whose last write fails must fail too: its output is cut off, and a run that takes it as complete would
//! report nothing for what is missing.
#![cfg(target_os = "linux")]
use std::process::Command;

#[test]
fn a_command_that_cannot_write_its_last_lines_fails() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("failed_write");
    std::fs::create_dir_all(&folder).expect("a folder");
    let request = folder.join("review.jsonl");
    std::fs::write(&request, "{\"checks\":[\"SelfRecursion\"]}\n").expect("a request");
    let run = |out: &str| {
        Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(["java-review", "--in", &request.to_string_lossy(), "--out", out])
            .output()
            .expect("the engine")
    };
    assert!(run(&folder.join("out").to_string_lossy()).status.success());
    let failed = run("/dev/full");
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("cannot write"));
}
