//! The preconditions of `Immutable` and `InlineMeInliner`, on a compiled library of `@Immutable`,
//! `@ImmutableTypeParameter` and `@InlineMe` types. Error Prone 2.50.0 reports in every file where the gate holds here
//! and in none where it does not (`tests/expected/errorprone-may-report-gates.json`).
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("errorprone-may-report-gates").join(name)
}

fn unique(case: &str) -> PathBuf {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("nitpicker-engine-gates-{}-{case}-{run}", std::process::id()))
}

fn library() -> PathBuf {
    let classes = unique("library");
    let mut sources = Vec::new();
    let mut pending = vec![fixture("library")];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).expect("library").flatten() {
            let path = entry.path();
            if path.is_dir() { pending.push(path) } else { sources.push(path) }
        }
    }
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME")).join("bin").join("javac");
    let compiled = Command::new(javac).arg("-d").arg(&classes).args(&sources).env_remove("JAVA_TOOL_OPTIONS").status();
    assert!(compiled.expect("javac runs").success());
    classes
}

/// The checks each file keeps, by file name relative to `dir`.
fn gate(dir: &Path, classes: Option<&Path>, checks: &str) -> Vec<(String, String)> {
    let out = unique("report").with_extension("json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg(dir).args(["--rules", "_ErrorProne", "--out"]).arg(&out).env("NP_EP_MAY_REPORT", checks);
    if let Some(classes) = classes {
        command.arg("--classpath").arg(classes);
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", dir.display());
    let mut rows: Vec<(String, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "_MayReport")
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (file.strip_prefix(&prefix).unwrap_or(file).to_string(), finding["message"].as_str().expect("message").to_string())
        })
        .collect();
    rows.sort();
    rows
}

fn written(case: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = unique(case);
    std::fs::create_dir_all(dir.join("p")).expect("folder");
    for (name, text) in files {
        std::fs::write(dir.join("p").join(name), text).expect("source");
    }
    dir
}

fn rows(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    entries.iter().map(|(file, checks)| (format!("p/{file}"), checks.to_string())).collect()
}

#[test]
fn immutable_holds_where_a_class_lambda_or_call_meets_an_immutable_type() {
    let classes = library();
    let found = gate(&fixture("immutable"), Some(&classes), "Immutable");
    let _ = std::fs::remove_dir_all(&classes);
    let expected = rows(&[
        ("Creates.java", "Immutable"),
        ("Generic.java", "Immutable"),
        ("Implements.java", "Immutable"),
        ("Lambda.java", "Immutable"),
        ("Plain.java", ""),
    ]);
    assert_eq!(found, expected);
}

#[test]
fn immutable_holds_for_an_unknown_supertype_or_a_named_annotation() {
    let files = [
        ("Unknown.java", "package p;\nclass Unknown extends missing.Base {}\n"),
        ("Named.java", "package p;\n@com.google.errorprone.annotations.Immutable\nclass Named {}\n"),
        ("Escaped.java", "package p;\nclass Escaped { String s = \"\\u0041\"; }\n"),
        ("Plain.java", "package p;\nclass Plain implements Runnable { public void run() { Runnable r = () -> {}; r.run(); } }\n"),
    ];
    let dir = written("immutable-alone", &files);
    let found = gate(&dir, None, "Immutable");
    let _ = std::fs::remove_dir_all(&dir);
    let expected = rows(&[("Escaped.java", "Immutable"), ("Named.java", "Immutable"), ("Plain.java", ""), ("Unknown.java", "Immutable")]);
    assert_eq!(found, expected);
}

#[test]
fn inline_me_inliner_holds_where_a_use_resolves_to_an_inline_me_member() {
    let classes = library();
    let found = gate(&fixture("inline"), Some(&classes), "InlineMeInliner");
    let _ = std::fs::remove_dir_all(&classes);
    let expected = rows(&[
        ("Builds.java", "InlineMeInliner"),
        ("Calls.java", "InlineMeInliner"),
        ("Plain.java", ""),
        ("Refers.java", "InlineMeInliner"),
        ("Sub.java", ""),
        ("SubCalls.java", "InlineMeInliner"),
        ("Unrelated.java", ""),
    ]);
    assert_eq!(found, expected);
}

#[test]
fn inline_me_inliner_holds_where_a_use_with_the_name_does_not_resolve() {
    let classes = library();
    let files = [("Unresolved.java", "package p;\nclass Unresolved { void f(Object o) { ((missing.Thing) o).stale(); } }\n")];
    let dir = written("inline-unresolved", &files);
    let found = gate(&dir, Some(&classes), "InlineMeInliner");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&classes);
    assert_eq!(found, rows(&[("Unresolved.java", "InlineMeInliner")]));
}
