//! Rows where the engine differed from Error Prone 2.50.0 on real code bases, each cut down to a case folder under
//! `fixtures/errorprone-compare-rows`: `lib` is compiled with javac onto the class path, `src` is checked.
//! `expected.txt` holds what Error Prone reports on `src` with the case's check: case, file, line, column and the first
//! line of the message.
use std::path::{Path, PathBuf};
use std::process::Command;

const CASES: &[(&str, &str)] = &[
    ("same-name-local", "SameNameButDifferent"),
    ("int-long-constants", "IntLongMath"),
    ("switch-rule-semicolon", "UnnecessarySemicolon"),
    ("slow-read-runner", "InputStreamSlowMultibyteRead"),
    ("doc-links", "InvalidLink"),
    ("object-to-string-variables", "ObjectToString"),
    ("bad-import-members", "BadImport"),
    ("void-diamond-result", "CheckReturnValue"),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone-compare-rows")
}

fn java_files(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|listed| listed.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    found.retain(|file| file.extension().is_some_and(|extension| extension == "java"));
    found.sort();
    found
}

fn engine_rows(case: &str, check: &str) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-compare-rows-{}-{case}", std::process::id()));
    let classes = dir.join("classes");
    std::fs::create_dir_all(&classes).expect("folder");
    let library = java_files(&root().join(case).join("lib"));
    if !library.is_empty() {
        let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
            .join("bin")
            .join("javac");
        let compiled = Command::new(javac)
            .arg("-g")
            .arg("-d")
            .arg(&classes)
            .args(&library)
            .env_remove("JAVA_TOOL_OPTIONS")
            .status()
            .expect("javac runs");
        assert!(compiled.success(), "{case}: the library compiles");
    }
    let out = dir.join("out.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg(root().join(case).join("src"))
        .args(["--rules", "_ErrorProne", "--errorprone-only", check, "--classpath"])
        .arg(&classes);
    assert!(command.arg("--out").arg(&out).status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut rows: Vec<(String, u64, u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == check)
        .map(|finding| {
            let file = finding["file"]
                .as_str()
                .expect("file")
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or_default()
                .to_string();
            let message = finding["message"]
                .as_str()
                .expect("message")
                .lines()
                .next()
                .unwrap_or_default()
                .to_string();
            (
                file,
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
                message,
            )
        })
        .collect();
    rows.sort();
    rows.into_iter()
        .map(|(file, line, column, message)| format!("{case}|{file}|{line}|{column}|{message}"))
        .collect()
}

#[test]
fn each_case_reports_what_error_prone_reports() {
    let expected = std::fs::read_to_string(root().join("expected.txt")).expect("expected rows");
    for (case, check) in CASES {
        let mut wanted: Vec<(String, u64, u64, String)> = expected
            .lines()
            .filter(|line| line.starts_with(&format!("{case}|")))
            .map(|line| {
                let parts: Vec<&str> = line.splitn(5, '|').collect();
                (
                    parts[1].to_string(),
                    parts[2].parse().expect("line"),
                    parts[3].parse().expect("column"),
                    parts[4].to_string(),
                )
            })
            .collect();
        wanted.sort();
        let wanted: Vec<String> = wanted
            .into_iter()
            .map(|(file, line, column, message)| format!("{case}|{file}|{line}|{column}|{message}"))
            .collect();
        assert_eq!(engine_rows(case, check), wanted, "{case}");
    }
}
