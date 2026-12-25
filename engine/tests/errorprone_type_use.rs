//! Type-use annotations in the types Error Prone names in its messages: InconsistentOverloads prints the parameter
//! type trees (annotations as written, `value = ` spelt out, integers in decimal), ImmutableEnumChecker prints the
//! field types (full annotation names, only the values written, also the type-use ones written among the modifiers).
//! The expected rows are what Error Prone 2.50.0 reported on the fixture. An annotation with values before a `...`
//! is left to Error Prone: the grammar does not read it.
mod handed;
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, u64, String);

fn run() -> (Vec<Row>, Vec<(String, String)>) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-type-use");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-type-use-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(["--errorprone-only", "InconsistentOverloads,ImmutableEnumChecker"])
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

#[test]
fn messages_print_type_use_annotations_as_error_prone_does() {
    let (found, handed) = run();
    let handed: Vec<(&str, &str)> = handed
        .iter()
        .map(|(file, check)| (file.as_str(), check.as_str()))
        .collect();
    assert_eq!(
        handed,
        [
            ("tu/Escapes.java", "ImmutableEnumChecker"),
            ("tu/Spread.java", "InconsistentOverloads")
        ]
    );
    let kept = |row: &&Row| !matches!(row.0.as_str(), "tu/Spread.java" | "tu/Escapes.java");
    let found: Vec<Row> = found.iter().filter(kept).cloned().collect();
    let listed = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("expected")
            .join("errorprone-type-use.json"),
    )
    .expect("expected");
    let mut expected: Vec<Row> = serde_json::from_str(&listed).expect("rows");
    expected.sort();
    let expected: Vec<Row> = expected.iter().filter(kept).cloned().collect();
    assert_eq!(found, expected);
    assert_eq!(expected.len(), 41);
}
