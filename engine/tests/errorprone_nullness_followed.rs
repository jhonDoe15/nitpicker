//! Places where the engine can work out what Error Prone's nullness says: a generic result in a file whose annotations
//! are not on type variables or supertypes, a class file's `@Nullable` generic result, a local of an earlier case
//! group, `X.this`, and a `try`-with-resources that assigns nothing. The rows are Error Prone 2.50.0's on the fixtures.
//! An annotated type variable or type argument, and a `try`-with-resources that assigns or branches, stay handed back.
mod handed;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

const CHECKS: &str = "ReferenceEquality,BoxedPrimitiveEquality,RedundantNullCheck";

#[test]
fn nullness_is_answered_where_error_prone_can_be_followed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let source = root.join("fixtures").join("errorprone-nullness-followed");
    let work = std::env::temp_dir().join(format!("nitpicker-engine-nullness-followed-{}", std::process::id()));
    let (classes, out) = (work.join("classes"), work.join("report.json"));
    std::fs::create_dir_all(&classes).expect("folder");
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME")).join("bin/javac");
    let compiled = Command::new(javac)
        .arg("-d")
        .arg(&classes)
        .args(["Nullable.java", "Env.java"].map(|name| source.join("lib").join(name)))
        .env_remove("JAVA_TOOL_OPTIONS")
        .status()
        .expect("javac runs");
    assert!(compiled.success());
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(source.join("p"))
        .arg("--classpath")
        .arg(&classes)
        .args(["--rules", "_ErrorProne", "--errorprone-only", CHECKS, "--out"])
        .arg(&out)
        .status()
        .expect("the engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(&out).expect("report")).expect("JSON");
    let _ = std::fs::remove_dir_all(&work);
    let prefix = format!("{}/", source.display());
    let handed: BTreeSet<String> = handed::handed_back(&report, &prefix)
        .into_iter()
        .map(|(file, _)| file.rsplit('/').next().expect("name").to_string())
        .collect();
    assert_eq!(
        handed,
        BTreeSet::from(["Argued.java", "Bounded.java", "Closed.java", "Joined.java"].map(String::from))
    );
    let mut found: Vec<(String, u64, u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let name = file.rsplit('/').next().expect("name");
            (
                format!("p/{name}"),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .filter(|(file, ..)| {
            !["p/Argued.java", "p/Bounded.java", "p/Closed.java", "p/Joined.java"].contains(&file.as_str())
        })
        .collect();
    found.sort();
    let expected = std::fs::read_to_string(root.join("expected").join("errorprone-nullness-followed.json"));
    let expected: Vec<(String, u64, u64, String)> = serde_json::from_str(&expected.expect("expected")).expect("rows");
    assert_eq!(found, expected);
}
