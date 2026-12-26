//! InlineMeInliner on uses of a compiled library: the `@InlineMe` values come from the class files. Without debug
//! information a class file names no parameters, so Error Prone (and the engine) leave uses of members that take
//! some alone. The rows come from Error Prone 2.50.0 run on the same sources and classes
//! (`tests/expected/errorprone-inliner-classpath.json`).
mod handed;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = (String, u64, u64, String);

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-inliner")
        .join(name)
}

fn unique(case: &str) -> PathBuf {
    std::env::temp_dir().join(format!("nitpicker-engine-inliner-{}-{case}", std::process::id()))
}

fn library(case: &str, options: &[&str]) -> PathBuf {
    let classes = unique(case);
    let mut sources = Vec::new();
    let mut pending = vec![fixture("library")];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).expect("library").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                sources.push(path);
            }
        }
    }
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    let compiled = Command::new(javac)
        .args(options)
        .arg("-d")
        .arg(&classes)
        .args(&sources)
        .env_remove("JAVA_TOOL_OPTIONS")
        .status();
    assert!(compiled.expect("javac runs").success());
    classes
}

/// The engine's findings for the check, and the files it hands back, on `dir` with the class folder.
fn run(dir: &Path, classes: &Path, case: &str) -> (Vec<Row>, Vec<String>) {
    let out = unique(case).with_extension("json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(dir)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .arg("--classpath")
        .arg(classes)
        .arg("--errorprone-only")
        .arg("InlineMeInliner")
        .status();
    assert!(status.expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", dir.display());
    let file = |finding: &serde_json::Value| {
        finding["file"]
            .as_str()
            .expect("file")
            .trim_start_matches(&prefix)
            .to_string()
    };
    let findings = report["findings"].as_array().expect("findings");
    let mut rows: Vec<Row> = findings
        .iter()
        .filter(|finding| finding["rule"] == "InlineMeInliner")
        .map(|finding| {
            (
                file(finding),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    let handed: BTreeSet<String> = handed::handed_back(&report, &prefix)
        .into_iter()
        .map(|(file, _)| file)
        .collect();
    (rows, handed.into_iter().collect())
}

fn expected(key: &str) -> Vec<Row> {
    let listed = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("expected")
            .join("errorprone-inliner-classpath.json"),
    )
    .expect("expected");
    let all: serde_json::Value = serde_json::from_str(&listed).expect("json");
    serde_json::from_value(all[key].clone()).expect("rows")
}

#[test]
fn inliner_reads_inline_me_from_class_files_without_parameter_names() {
    let classes = library("plain", &[]);
    let found = run(&fixture("uses"), &classes, "plain-run");
    let _ = std::fs::remove_dir_all(&classes);
    assert_eq!(found, (expected("plain"), Vec::new()));
}

#[test]
fn inliner_reads_parameter_names_from_debug_information() {
    let classes = library("debug", &["-g"]);
    let found = run(&fixture("uses"), &classes, "debug-run");
    let _ = std::fs::remove_dir_all(&classes);
    assert_eq!(found, (expected("debug"), Vec::new()));
}

#[test]
fn inliner_hands_back_a_use_with_the_name_that_does_not_resolve() {
    let classes = library("unresolved", &["-g"]);
    let dir = unique("unresolved-sources");
    std::fs::create_dir_all(dir.join("p")).expect("folder");
    let text = "package p;\nclass Unresolved { void f(Object o) { ((missing.Thing) o).stale(); } }\n";
    std::fs::write(dir.join("p").join("Unresolved.java"), text).expect("source");
    let found = run(&dir, &classes, "unresolved-run");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&classes);
    assert_eq!(found, (Vec::new(), vec!["p/Unresolved.java".to_string()]));
}

#[test]
fn inliner_imports_a_class_that_a_local_name_hides_as_error_prone_does() {
    let classes = library("shadowed", &["-g"]);
    let dir = unique("shadowed-sources");
    let shared = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone")
        .join("e")
        .join("inliner");
    for (folder, file) in [("inla", "Api.java"), ("inlb", "Helper.java")] {
        std::fs::create_dir_all(dir.join(folder)).expect("folder");
        std::fs::copy(shared.join(folder).join(file), dir.join(folder).join(file)).expect("copy");
    }
    std::fs::create_dir_all(dir.join("q")).expect("folder");
    std::fs::copy(
        fixture("shadowed").join("q").join("L.java"),
        dir.join("q").join("L.java"),
    )
    .expect("copy");
    let (rows, handed) = run(&dir, &classes, "shadowed-run");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&classes);
    let rows: Vec<Row> = rows.into_iter().filter(|row| row.0 == "q/L.java").collect();
    assert_eq!((rows, handed), (expected("shadowed"), vec!["q/L.java".to_string()]));
}
