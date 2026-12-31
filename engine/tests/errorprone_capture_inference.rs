//! CheckReturnValue offers `x = x.call()` inside a lambda only when the lambda parameter's type is not a captured
//! wildcard. Where that type comes from a generic method inferred over wildcard types, the engine infers it the way
//! javac does. Rows of Error Prone 2.50.0 on `cap/Calls.java`, `cap/Inferred.java`, `cap/Arguments.java` and
//! `cap/Members.java`, where a result that cannot go back into the parameter needs no inference; `cap/Undecided.java`
//! holds a form the engine still hands back.
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, u64, String);

#[test]
fn lambda_parameters_of_generic_calls_over_wildcards_are_captured_where_javac_captures_them() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let base = root.join("tests").join("fixtures").join("errorprone-capture-inference");
    let annotations = root.join("tests/fixtures/errorprone/com/google/errorprone/annotations");
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-capture-inference-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let list = dir.join("sources.txt");
    let mut sources: Vec<String> = [
        "Calls.java",
        "Inferred.java",
        "Arguments.java",
        "Members.java",
        "Undecided.java",
    ]
    .iter()
    .map(|name| base.join("cap").join(name).display().to_string())
    .collect();
    sources.extend(
        ["CheckReturnValue.java", "CanIgnoreReturnValue.java"]
            .iter()
            .map(|name| annotations.join(name).display().to_string()),
    );
    std::fs::write(&list, sources.join("\n") + "\n").expect("list");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("--files")
        .arg(&list)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .arg("--errorprone-only")
        .arg("CheckReturnValue")
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let prefix = format!("{}/", base.display());
    let relative = |file: &str| file.strip_prefix(&prefix).unwrap_or(file).to_string();
    let handed: Vec<String> = report["handBacks"]
        .as_array()
        .expect("hand-backs")
        .iter()
        .map(|entry| relative(entry["file"].as_str().expect("file")))
        .collect();
    assert_eq!(handed, ["cap/Undecided.java"]);
    let mut found: Vec<Row> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| !handed.contains(&relative(finding["file"].as_str().expect("file"))))
        .map(|finding| {
            (
                relative(finding["file"].as_str().expect("file")),
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    found.sort();
    let listed = std::fs::read_to_string(
        root.join("tests")
            .join("expected")
            .join("errorprone-capture-inference.json"),
    )
    .expect("expected");
    let mut expected: Vec<Row> = serde_json::from_str(&listed).expect("rows");
    expected.sort();
    assert_eq!(found, expected);
}
