//! AutoValueBoxedValues, BundleDeserializationCast, MislabeledAndroidString and MisformattedTestData. The expected rows
//! are what Error Prone 2.50.0 reported on each fixture, with `-XDandroidCompatible=true` for the Android one; without
//! that flag Error Prone reports no Android row. MisformattedTestData needs google-java-format, so the engine leaves
//! each file that may have a row to Error Prone. Each fixture also has a file the engine leaves to Error Prone: a
//! `@SuppressWarnings` value it does not read, and cast types javac prints with names the engine does not hold.
mod handed;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = (String, String, u64, u64, String);

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn run(case: &str, checks: &str, options: &[&str]) -> (Vec<Row>, Vec<(String, String)>) {
    let source = fixture(case);
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-android-auto-value-{}-{case}-{}.json",
        std::process::id(),
        options.len()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(options)
        .args(["--errorprone-only", checks])
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let mut found: Vec<Row> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (
                file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    found.sort();
    (found, handed::handed_back(&report, &prefix).into_iter().collect())
}

fn expected(name: &str) -> Vec<Row> {
    let listed = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("expected")
            .join(format!("{name}.json")),
    )
    .expect("expected");
    let mut rows: Vec<Row> = serde_json::from_str(&listed).expect("rows");
    rows.sort();
    rows
}

/// The engine's rows, with the files it leaves to Error Prone taken out of both sides; those files are listed.
fn compared(case: &str, checks: &str, options: &[&str], name: &str, handed: &[&str]) {
    let (found, left) = run(case, checks, options);
    let left: Vec<&str> = left.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(left, handed, "files left to Error Prone");
    let kept = |row: &&Row| !handed.contains(&row.0.as_str());
    let found: Vec<Row> = found.iter().filter(kept).cloned().collect();
    let wanted: Vec<Row> = expected(name).iter().filter(kept).cloned().collect();
    assert_eq!(found, wanted);
}

#[test]
fn boxed_auto_value_getters_are_reported_with_the_fix_error_prone_shows() {
    compared(
        "errorprone-auto-value-boxed",
        "AutoValueBoxedValues",
        &[],
        "errorprone-auto-value-boxed",
        &["av/Constant.java"],
    );
}

#[test]
fn bundle_casts_and_mislabeled_strings_are_reported_like_error_prone_in_an_android_compile() {
    let checks = "BundleDeserializationCast,MislabeledAndroidString";
    compared(
        "errorprone-android-casts",
        checks,
        &["--android-compatible"],
        "errorprone-android-casts",
        &["Inners.java"],
    );
    assert_eq!(run("errorprone-android-casts", checks, &[]), (vec![], vec![]));
}

#[test]
fn files_passing_one_literal_to_a_test_helper_are_left_to_error_prone() {
    let (found, left) = run("errorprone-misformatted", "MisformattedTestData", &[]);
    assert_eq!(found, vec![]);
    assert!(
        left.iter().all(|(_, check)| check == "MisformattedTestData"),
        "{left:?}"
    );
    let handed: Vec<String> = left.into_iter().map(|(file, _)| file).collect();
    let listed = [
        "td/Formatted.java",
        "td/Lines.java",
        "td/Misformatted.java",
        "td/NotJava.java",
        "td/Refactoring.java",
    ];
    assert_eq!(handed, listed);
    for (file, ..) in expected("errorprone-misformatted") {
        assert!(
            handed.contains(&file),
            "{file} has an Error Prone row but stays on the engine"
        );
    }
    assert_eq!(
        run("errorprone-misformatted", "MisformattedTestData", &["--release", "11"]),
        (vec![], vec![])
    );
}
