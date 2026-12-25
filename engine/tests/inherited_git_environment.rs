//! `GitWithInheritedEnvironmentInTest` over `fixtures/git-environment`: git commands of tests that change a repository in
//! another folder and keep the caller's environment, written out, collected in a list or passed to a helper.
use std::path::Path;
use std::process::Command;

#[test]
fn a_test_that_writes_with_git_in_another_folder_keeps_the_callers_variables_out() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/git-environment/src");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-git-environment-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "GitWithInheritedEnvironmentInTest", "--main-roots"])
        .arg(source.join("main/java"))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let place = |finding: &serde_json::Value| {
        let file = Path::new(finding["file"].as_str().expect("file"))
            .file_name()
            .expect("name")
            .to_string_lossy();
        format!("{file}:{}", finding["line"])
    };
    let mut places: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(place)
        .collect();
    places.sort();
    let lines = [14, 15, 16, 17, 18, 19, 23, 34, 42, 52, 57, 73];
    let mut expected: Vec<String> = lines
        .iter()
        .map(|line| format!("WritesElsewhereTest.java:{line}"))
        .collect();
    expected.insert(0, "TempRepo.java:14".to_string());
    assert_eq!(places, expected);
}
