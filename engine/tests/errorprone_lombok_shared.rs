//! Lombok before 1.18.38 copies an annotation onto what it writes with the annotation's own name and arguments, so
//! Error Prone reads that name at the position of the written member, and it sets only the modifier of a member
//! `@UtilityClass`, which keeps its outer instance. `fixtures/errorprone-lombok-shared` comes with the class files javac
//! and Lombok 1.18.36 wrote for it (`errorprone-lombok-shared-classes`); `expected/errorprone-lombok-shared.json` holds
//! Error Prone 2.50.0's and NullAway 0.14.2's rows there with Lombok 1.18.36 (`StringConcatToTextBlock` switched off,
//! as Java runs do after its crash on Lombok's null checks), without findings inside generated code. `Wild` names
//! Lombok's annotations through `import lombok.*`, so its `Tag`, made copyable in `lombok.config`, is not one of them. The fixture
//! declares the Lombok annotations it uses in `lombok/`; only the rows of `old/` are compared.
mod handed;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counts the engine runs of this process: tests run at once and several ask for the same Lombok version.
static RUNS: AtomicUsize = AtomicUsize::new(0);

type Row = (String, String, u64, u64);

const FULLY_QUALIFIED: &str = "UnnecessarilyFullyQualified";

/// The rows of a run and the (file, check) pairs it leaves to Error Prone, both under `old/`.
fn run(version: &str) -> (BTreeMap<Row, String>, Vec<(String, String)>) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let source = fixtures.join("errorprone-lombok-shared");
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-lombok-shared-{version}-{}-{run}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args([
            "--rules",
            "_ErrorProne",
            "--lombok",
            "--lombok-version",
            version,
            "--out",
        ])
        .arg(&out)
        .arg("--classes")
        .arg(fixtures.join("errorprone-lombok-shared-classes"))
        .args(["--nullaway-packages", "old"])
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let written = format!("{prefix}old/");
    let handed = handed::handed_back(&report, &prefix)
        .into_iter()
        .filter(|(file, _)| file.starts_with("old/"))
        .collect();
    let findings = report["findings"].as_array().expect("findings").iter();
    let findings = findings.filter(|finding| {
        finding["rule"] != "_Crash" && finding["file"].as_str().is_some_and(|file| file.starts_with(&written))
    });
    let rows = findings
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let row = (
                file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
            );
            (row, finding["message"].as_str().expect("message").to_string())
        })
        .collect();
    (rows, handed)
}

fn expected() -> Vec<Row> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("errorprone-lombok-shared.json");
    serde_json::from_str(&std::fs::read_to_string(file).expect("expected")).expect("rows")
}

#[test]
fn a_file_with_a_qualified_name_lombok_copies_goes_back_to_error_prone_for_that_check() {
    let (found, handed) = run("1.18.36");
    let file = |name: &str| (name.to_string(), FULLY_QUALIFIED.to_string());
    assert_eq!(
        handed,
        [file("old/Copied.java"), file("old/Made.java"), file("old/Wild.java")]
    );
    let compared: Vec<Row> = found.into_keys().collect();
    let mut wanted: Vec<Row> = expected()
        .into_iter()
        .filter(|row| !(row.1 == FULLY_QUALIFIED && handed.iter().any(|(name, _)| *name == row.0)))
        .collect();
    wanted.sort();
    assert_eq!(compared, wanted);
}

#[test]
fn a_member_utility_class_that_keeps_its_outer_instance_can_be_static_without_a_fix() {
    let (found, _) = run("1.18.36");
    let message = found
        .iter()
        .find(|(row, _)| row.0 == "old/Holder.java" && row.1 == "ClassCanBeStatic")
        .map(|(_, message)| message.as_str());
    assert_eq!(
        message,
        Some("[ClassCanBeStatic] Inner class is non-static but does not reference enclosing class")
    );
}

#[test]
fn from_lombok_1_18_38_the_copies_are_its_own_and_nothing_goes_back() {
    let (found, handed) = run("1.18.38");
    assert_eq!(handed, vec![]);
    assert!(
        found
            .keys()
            .any(|row| row.0 == "old/Copied.java" && row.1 == FULLY_QUALIFIED)
    );
}
