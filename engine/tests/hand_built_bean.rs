//! `HandBuiltBean` (#5055) over `fixtures/beans`, with a stand-in for Spring's stereotype.
use std::path::Path;
use std::process::Command;

fn lines(folders: &[&str]) -> Vec<(String, u64)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/beans");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-beans-{}-{}.json",
        std::process::id(),
        folders.len()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(folders.iter().map(|folder| fixtures.join(folder)))
        .args(["--rules", "HandBuiltBean", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut found: Vec<(String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"]
                .as_str()
                .expect("file")
                .rsplit(['/', '\\'])
                .next()
                .expect("name");
            (file.to_string(), finding["line"].as_u64().expect("line"))
        })
        .collect();
    found.sort();
    found
}

#[test]
fn a_copy_that_misses_what_the_container_does_is_reported() {
    let expected: Vec<(String, u64)> = [5, 6].iter().map(|line| ("Reported.java".to_string(), *line)).collect();
    assert_eq!(lines(&["app", "lib"]), expected);
}
