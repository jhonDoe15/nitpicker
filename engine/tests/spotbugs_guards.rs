use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const WAIT: &str = "UW_UNCOND_WAIT";

#[test]
fn guard_rows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-guards");
    let out = std::env::temp_dir().join(format!("nitpicker-guards-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root)
        .args(["--format", "legacy", "--rules", "_SpotBugs", "--spotbugs-exact", "--spotbugs-only"])
        .arg(WAIT)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    std::fs::remove_file(out).unwrap();
    let mut actual = Vec::new();
    for row in report["findings"].as_array().unwrap() {
        let file = Path::new(row["file"].as_str().unwrap()).file_name().unwrap().to_str().unwrap();
        actual.push(json!([file, row["line"], row["rule"], row["priority"], row["message"], row["arguments"]]));
    }
    let wait = |line, label: &str| {
        let message = format!("Unconditional wait in {label}");
        json!(["Waits.java", line, WAIT, 2, message, [label]])
    };
    let expected = [
        wait(7, "Waits.plain()"),
        wait(15, "Waits.outside()"),
        wait(34, "Waits.reset()"),
    ];
    actual.sort_by_key(|row| (row[0].as_str().unwrap().to_owned(), row[1].as_u64().unwrap()));
    assert_eq!(actual, expected);
}
