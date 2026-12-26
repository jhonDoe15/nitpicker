//! The class reader and the frame analysis against ASM 9.9. The expected files are what
//! `parity/bytecode/Dump.java` prints from ASM's tree API for the same class files
//! (`parity/bytecode/compare.sh` runs both sides on any jar or folder). `fixtures/bytecode/classes/shapes` is
//! `fixtures/bytecode/src` compiled with `javac -g -parameters --release 21`; `classes/made` and the
//! `Repository` interface under `classes/org` come from `parity/bytecode/Fixtures.java`.
use std::path::Path;
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn dump(arguments: &[&str], classes: &str) -> (String, String) {
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("bytecode-dump")
        .args(arguments)
        .arg(root().join("tests/fixtures").join(classes))
        .output()
        .expect("engine runs");
    assert!(run.status.success());
    (
        String::from_utf8(run.stdout).expect("text"),
        String::from_utf8(run.stderr).expect("text"),
    )
}

fn assert_same(expected_file: &str, found: &str) {
    let expected =
        std::fs::read_to_string(root().join("tests/expected/bytecode").join(expected_file)).expect("expected file");
    let different = expected
        .lines()
        .zip(found.lines())
        .position(|(expected, found)| expected != found);
    if let Some(line) = different {
        panic!(
            "{expected_file} line {}:\n asm:    {}\n engine: {}",
            line + 1,
            expected.lines().nth(line).unwrap(),
            found.lines().nth(line).unwrap()
        );
    }
    assert_eq!(
        expected.lines().count(),
        found.lines().count(),
        "{expected_file}: number of lines"
    );
}

#[test]
fn nodes_and_source_frames_equal_asm() {
    let (text, notes) = dump(&[], "bytecode/classes");
    assert_same("classes.txt", &text);
    assert_eq!(notes, "");
}

#[test]
fn basic_frames_equal_asm() {
    assert_same(
        "classes-basic.digest",
        &dump(&["--digest", "--interpreter", "basic"], "bytecode/classes").0,
    );
}

#[test]
fn nodes_without_stack_map_frames_equal_asm() {
    assert_same(
        "classes-skip-frames.digest",
        &dump(&["--digest", "--skip-frames"], "bytecode/classes").0,
    );
}

/// The spring-arch fixture classes belong to other tests and change with them, so no ASM output is kept for them:
/// every one of them must be read and analysed, and `compare.sh` shows that the text equals ASM's.
#[test]
fn spring_architecture_fixture_classes_are_read_and_analysed() {
    let (text, notes) = dump(&["--stats"], "spring-arch-classes");
    assert!(
        text.contains(" unreadable 0 ") && text.ends_with(" unanalyzable 0\n"),
        "{text}"
    );
    assert_eq!(notes, "");
}
