//! `LiveScheduledJobInTest` over `fixtures/live-scheduled-job`: a context test that runs a job by hand is reported only
//! when the timer of the same job surely fires in it and can break what the test expects. Each folder under
//! `fixtures/live-scheduled-job-cases` holds the files that one case adds to that project or replaces in it, and is
//! named after what it tries: `reported` cases have one finding, `silent` ones have none.
use std::path::{Path, PathBuf};
use std::process::Command;

const TESTS: &str = "src/test/java";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn reported_lines(project: &Path, out: &Path) -> Vec<u64> {
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(project)
        .args(["--rules", "LiveScheduledJobInTest", "--main-roots"])
        .arg(project.join("src/main/java"))
        .arg("--out")
        .arg(out)
        .status()
        .expect("engine runs");
    assert!(status.success(), "{}", project.display());
    let written = std::fs::read_to_string(out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&written).expect("json");
    let findings = report["findings"].as_array().expect("findings");
    findings
        .iter()
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect()
}

fn copy(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).expect("folder") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::create_dir_all(to).expect("folder");
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn cases(kind: &str) -> Vec<PathBuf> {
    let folder = fixtures().join("live-scheduled-job-cases").join(kind);
    std::fs::read_dir(folder)
        .expect("cases")
        .map(|entry| entry.expect("entry").path())
        .collect()
}

/// The cases of a kind that do not have `findings` findings.
fn wrong_cases(kind: &str, findings: usize) -> Vec<String> {
    let base = fixtures().join("live-scheduled-job");
    let scratch = std::env::temp_dir().join(format!("nitpicker-engine-live-job-{kind}-{}", std::process::id()));
    let mut wrong = Vec::new();
    for case in cases(kind) {
        let name = case.file_name().expect("name").to_string_lossy().into_owned();
        let project = scratch.join(&name);
        copy(&base, &project);
        std::fs::remove_dir_all(project.join(TESTS)).expect("the tests of the project itself");
        copy(&case, &project);
        if reported_lines(&project, &scratch.join("report.json")).len() != findings {
            wrong.push(name);
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    wrong
}

#[test]
fn a_test_that_races_with_the_timer_of_the_job_it_runs_is_reported() {
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-live-scheduled-job-{}.json",
        std::process::id()
    ));
    let lines = reported_lines(&fixtures().join("live-scheduled-job"), &out);
    let _ = std::fs::remove_file(&out);
    assert_eq!(lines, vec![40, 46, 53]);
}

#[test]
fn every_way_to_run_beside_the_timer_is_reported() {
    assert_eq!(wrong_cases("reported", 1), Vec::<String>::new());
}

#[test]
fn a_timer_that_may_be_off_or_do_no_harm_is_not_reported() {
    assert_eq!(wrong_cases("silent", 0), Vec::<String>::new());
}
