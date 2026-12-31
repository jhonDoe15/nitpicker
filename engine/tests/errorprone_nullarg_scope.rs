//! NullArgumentForNonNullParameter outside com.google.common: Error Prone reads no reference parameter there as
//! non-null, whatever its annotations, so the engine settles those calls without handing the file back. The same
//! shapes inside com.google.common still hand back, and the rows the engine reports match Error Prone 2.50.0. A call
//! the engine cannot resolve is handed back only when it is given `null` or could be given a `Void` value that counts.
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

const CHECK: &str = "NullArgumentForNonNullParameter";

#[test]
fn null_arguments_outside_guava_are_settled_like_error_prone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let source = root.join("fixtures").join("nullarg-scope");
    let out = std::env::temp_dir().join(format!("nitpicker-engine-nullarg-scope-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--errorprone-only", CHECK, "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let relative = |file: &str| file.strip_prefix(&prefix).unwrap_or(file).to_string();
    let findings = report["findings"].as_array().expect("findings");
    let handed: BTreeSet<String> = report["handBacks"]
        .as_array()
        .expect("hand-backs")
        .iter()
        .filter(|hand_back| {
            hand_back["rules"]
                .as_array()
                .is_some_and(|rules| rules.iter().any(|rule| rule == CHECK))
        })
        .map(|hand_back| relative(hand_back["file"].as_str().expect("file")))
        .collect();
    let mut found: Vec<(String, u64, u64)> = findings
        .iter()
        .filter(|finding| finding["rule"] == CHECK)
        .map(|finding| {
            (
                relative(finding["file"].as_str().expect("file")),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
            )
        })
        .filter(|(file, _, _)| !handed.contains(file))
        .collect();
    found.sort();
    let rows: Vec<(String, String, u64, u64)> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("errorprone-nullarg-scope.json")).expect("expected"),
    )
    .expect("rows");
    let mut expected: Vec<(String, u64, u64)> = rows
        .into_iter()
        .filter(|(file, ..)| !handed.contains(file))
        .map(|(file, _, line, column)| (file, line, column))
        .collect();
    expected.sort();
    assert_eq!(found, expected);
    assert_eq!(
        handed,
        BTreeSet::from([
            "com/google/common/nullargscope/Unsure.java".to_string(),
            "unresolved/Nulled.java".to_string(),
            "unresolved/Voided.java".to_string(),
        ])
    );
}
