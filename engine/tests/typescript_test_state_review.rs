use std::path::Path;
use std::process::Command;

const SLEEP: (&str, &str, &str) = ("no-fixed-sleep-synchronization", "fixed-sleep-edges", "// sleeps");
const SHARED: (&str, &str, &str) = ("no-shared-test-state", "shared-state-edges", "// shared");

fn assert_marked((rule, folder, mark): (&str, &str, &str), file: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(folder)
        .join(file);
    let list = std::env::temp_dir().join(format!(
        "nitpicker-state-review-{}-{folder}-{file}.tsv",
        std::process::id()
    ));
    std::fs::write(&list, format!("{}\ttest/{file}", path.display())).expect("list");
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

#[test]
fn a_wrapper_with_checks_and_a_helper_of_a_helper_are_blind_waits() {
    assert_marked(SLEEP, "blind.ts");
}

#[test]
fn polling_a_zero_delay_and_an_unawaited_timer_are_silent() {
    assert_marked(SLEEP, "polling.ts");
}

#[test]
fn a_file_with_fake_timers_keeps_its_unawaited_forms() {
    assert_marked(SLEEP, "faked.ts");
}

#[test]
fn a_handed_over_function_and_a_limit_are_silent() {
    assert_marked(SLEEP, "handed.ts");
}

#[test]
fn a_collection_that_hooks_or_tests_clean_is_silent() {
    assert_marked(SHARED, "cleaned.ts");
}

#[test]
fn a_cast_collection_is_still_shared() {
    assert_marked(SHARED, "cast.ts");
}

#[test]
fn a_property_each_test_sets_before_reading_it_is_not_shared() {
    assert_marked(SHARED, "steered.ts");
}

#[test]
fn the_rarer_forms_of_a_sleep_are_told_apart() {
    assert_marked(SLEEP, "rarer.ts");
    assert_marked(SLEEP, "faked-rarer.ts");
}

#[test]
fn the_rarer_forms_of_a_shared_collection_are_told_apart() {
    assert_marked(SHARED, "rarer.ts");
}
