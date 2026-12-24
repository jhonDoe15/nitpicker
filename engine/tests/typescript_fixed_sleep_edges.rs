use std::path::Path;
use std::process::Command;

fn assert_marked(file: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/fixed-sleep-edges")
        .join(file);
    let list = std::env::temp_dir().join(format!(
        "nitpicker-sleep-edges-{}-{file}.tsv",
        std::process::id()
    ));
    std::fs::write(&list, format!("{}\ttest/{file}", path.display())).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "typescript-lint",
            "--format",
            "legacy",
            "--rules",
            "no-fixed-sleep-synchronization",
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
        .filter(|(_, text)| text.ends_with("// sleeps"))
        .map(|(line, _)| line)
        .collect();
    assert_eq!(reported, marked, "{file}");
}

#[test]
fn a_wrapper_with_checks_and_a_helper_of_a_helper_are_blind_waits() {
    assert_marked("blind.ts");
}

#[test]
fn polling_a_zero_delay_and_an_unawaited_timer_are_silent() {
    assert_marked("polling.ts");
}

#[test]
fn a_file_with_fake_timers_keeps_its_unawaited_forms() {
    assert_marked("faked.ts");
}
