//! IncompatibleArgumentType with `@CompatibleWith` naming a type parameter of the called method: the engine infers it
//! where every parameter mentioning it is the bare variable and the arguments agree, and hands the file back otherwise.
//! Rows of Error Prone 2.50.0 on `inf/Methods.java`; `inf/Undecided.java` holds the calls the engine hands back.
mod handed;
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, u64, String);

#[test]
fn method_type_parameters_are_inferred_for_plain_calls() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let base = root
        .join("tests")
        .join("fixtures")
        .join("errorprone-compatible-inferred");
    let annotation = root.join("tests/fixtures/errorprone/com/google/errorprone/annotations/CompatibleWith.java");
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-compatible-inferred-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let list = dir.join("sources.txt");
    let sources = ["Methods.java", "Undecided.java"].map(|name| base.join("inf").join(name).display().to_string());
    std::fs::write(
        &list,
        format!("{}\n{}\n{}\n", sources[0], sources[1], annotation.display()),
    )
    .expect("list");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("--files")
        .arg(&list)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .arg("--errorprone-only")
        .arg("IncompatibleArgumentType")
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let prefix = format!("{}/", base.display());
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
                finding["message"]
                    .as_str()
                    .expect("message")
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_string(),
            )
        })
        .collect();
    found.sort();
    let listed = std::fs::read_to_string(
        root.join("tests")
            .join("expected")
            .join("errorprone-compatible-inferred.json"),
    )
    .expect("expected");
    let mut expected: Vec<Row> = serde_json::from_str(&listed).expect("rows");
    expected.sort();
    assert_eq!(found, expected);
    let handed: Vec<(String, String)> = handed::handed_back(&report, &prefix).into_iter().collect();
    assert_eq!(
        handed,
        [("inf/Undecided.java".to_string(), "IncompatibleArgumentType".to_string())]
    );
}
