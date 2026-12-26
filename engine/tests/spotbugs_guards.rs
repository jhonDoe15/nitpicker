use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const REPEAT: &str = "RpC_REPEATED_CONDITIONAL_TEST";
const WAIT: &str = "UW_UNCOND_WAIT";

#[test]
fn guard_rows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-guards");
    let out = std::env::temp_dir().join(format!("nitpicker-guards-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--spotbugs-only"])
        .arg(format!("{WAIT},{REPEAT}"))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    std::fs::remove_file(out).unwrap();
    let mut actual = Vec::new();
    for row in report["findings"].as_array().unwrap() {
        let file = Path::new(row["file"].as_str().unwrap())
            .file_name()
            .unwrap()
            .to_str()
            .unwrap();
        let data = &row["data"];
        actual.push(json!([
            file,
            row["line"],
            row["rule"],
            data["priority"],
            row["message"],
            data["arguments"]
        ]));
    }
    let wait = |line, label: &str| {
        let message = format!("Unconditional wait in {label}");
        json!(["Waits.java", line, WAIT, 2, message, [label]])
    };
    let repeat = |line, priority, label: &str| {
        let message = format!("Repeated conditional test in {label}");
        json!(["Repeated.java", line, REPEAT, priority, message, [label]])
    };
    let expected = [
        repeat(5, 1, "Repeated.equal(int)"),
        repeat(9, 1, "Repeated.field()"),
        repeat(13, 1, "Repeated.chain(int)"),
        repeat(17, 2, "Repeated.group(boolean, boolean)"),
        repeat(21, 1, "Repeated.sequence(int)"),
        repeat(26, 2, "Repeated.nested(boolean)"),
        repeat(33, 2, "Repeated.call(String)"),
        repeat(38, 1, "Repeated.doTail(int)"),
        repeat(70, 1, "Repeated.prefix(int)"),
        repeat(98, 1, "Repeated.forHeader()"),
        repeat(114, 1, "Repeated.staticArgument()"),
        wait(7, "Waits.plain()"),
        wait(15, "Waits.outside()"),
        wait(34, "Waits.reset()"),
    ];
    actual.sort_by_key(|row| (row[0].as_str().unwrap().to_owned(), row[1].as_u64().unwrap()));
    assert_eq!(actual, expected);
}
