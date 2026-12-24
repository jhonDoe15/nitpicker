//! Design tests for no-fixed-sleep-synchronization and no-shared-test-state: other forms of the same flaky test, and
//! the tests that look like one. Each fixture marks every line that must be reported.
use std::path::Path;
use std::process::Command;

fn assert_marked(rule: &str, file: &str, mark: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(file);
    let name = file.replace('/', "-");
    let list = std::env::temp_dir().join(format!(
        "nitpicker-test-state-{}-{name}.tsv",
        std::process::id()
    ));
    std::fs::write(&list, format!("{}\ttest/{name}", path.display())).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--format",
            "legacy",
            "--rules",
            rule,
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
    let marked: Vec<u64> = (1..)
        .zip(source.lines())
        .filter(|(_, text)| text.ends_with(mark))
        .map(|(line, _)| line)
        .collect();
    assert_eq!(reported, marked, "{file}");
}

/// A sleep in a function that is handed to the code under test plays slow work: the test does not wait for it blindly.
#[test]
fn a_sleep_that_plays_slow_work_is_silent() {
    assert_marked(
        "no-fixed-sleep-synchronization",
        "fixed-sleep-forms/slow-work.ts",
        "// sleeps",
    );
}

/// A helper is reported once, where its timer is, when a test waits for it.
#[test]
fn a_test_that_waits_for_a_timer_in_any_form_is_reported() {
    assert_marked(
        "no-fixed-sleep-synchronization",
        "fixed-sleep-forms/waits.ts",
        "// sleeps",
    );
}

/// A constant list, map, set or object that one test changes and another uses is shared state like a `let`.
#[test]
fn a_collection_that_tests_change_and_share_is_reported() {
    assert_marked(
        "no-shared-test-state",
        "shared-test-collections/changed.ts",
        "// shared",
    );
}

/// Emptied by a hook around each test, filled once, used by one test, or only read again by the cleanup at the end.
#[test]
fn a_collection_that_no_test_sees_changed_is_silent() {
    assert_marked(
        "no-shared-test-state",
        "shared-test-collections/left-alone.ts",
        "// shared",
    );
}
