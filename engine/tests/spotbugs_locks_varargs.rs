use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const LOCK: &str = "WL_USING_GETCLASS_RATHER_THAN_CLASS_LITERAL";
const ARRAY: &str = "VA_PRIMITIVE_ARRAY_PASSED_TO_OBJECT_VARARG";

#[test]
fn lock_and_array_rows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/spotbugs-locks-varargs");
    let out = std::env::temp_dir().join(format!("nitpicker-locks-varargs-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--spotbugs-only"])
        .arg(format!("{LOCK},{ARRAY}"))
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
    let lock = |line, priority, label: &str| {
        let message = format!("Synchronization on getClass rather than class literal in {label}");
        json!(["Locks.java", line, LOCK, priority, message, [label]])
    };
    let array = |line, priority, kind: &str, target: &str, label: &str| {
        let message = format!("{kind} passed to varargs method {target} in {label}");
        json!(["Varargs.java", line, ARRAY, priority, message, [kind, target, label]])
    };
    let list = "java.util.Arrays.asList(Object[])";
    let arrays = "Varargs.arrays(int[], long[], byte[], char[])";
    let expected = [
        lock(4, 1, "Locks.increment()"),
        lock(7, 1, "Locks.read()"),
        lock(10, 2, "Locks.empty()"),
        lock(23, 2, "Alone.update()"),
        lock(53, 1, "Bodied.add()"),
        lock(65, 2, "Casts.object()"),
        lock(68, 2, "Casts.own()"),
        array(9, 1, "int[]", list, arrays),
        array(10, 1, "long[]", list, arrays),
        array(12, 1, "char[]", list, arrays),
        array(13, 2, "int[]", "Varargs.collect(Object[])", arrays),
        array(
            14,
            2,
            "int[]",
            "java.util.Collections.addAll(Collection, Object[])",
            arrays,
        ),
        array(21, 1, "int[]", list, arrays),
        array(30, 1, "double[]", list, "Varargs.local()"),
    ];
    actual.sort_by_key(|row| (row[0].as_str().unwrap().to_owned(), row[1].as_u64().unwrap()));
    assert_eq!(actual, expected);
}
