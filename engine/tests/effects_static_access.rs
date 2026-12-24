//! `StaticIoAccess`: `fixtures/effects/classes/static_access` is `fixtures/effects/src/static_access` compiled with
//! `javac -g -proc:none --release 21` against `stubs`.
use serde_json::Value;
use std::path::Path;
use std::process::Command;

#[test]
fn only_io_through_statically_held_state_is_reported() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-static-access");
    std::fs::create_dir_all(&folder).expect("work folder");
    let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
    let text = format!("main {}\nclasspath {}\n", root.join("static_access").display(), root.join("stubs").display());
    std::fs::write(&input, text).expect("input");
    let _ = std::fs::remove_file(&output);
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["effects", "--input", input.to_str().expect("path"), "--output", output.to_str().expect("path")])
        .output()
        .expect("engine runs");
    let report = std::fs::read_to_string(&output)
        .unwrap_or_else(|_| panic!("engine failed: {}", String::from_utf8_lossy(&run.stderr)));
    let report: Value = serde_json::from_str(&report).expect("json");
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or("").to_string();
    let rows = report["violations"].as_array().expect("rows").iter();
    let mut found: Vec<(String, String, String)> = rows
        .filter(|row| row["rule"] == "StaticIoAccess")
        .map(|row| (text(row, "method"), text(row, "holder"), text(row, "kind")))
        .collect();
    found.sort();
    let expected = [
        ("Composed.send", "Https", "remote"),
        ("Orders.cycleFirst", "Cycle", "remote"),
        ("Orders.cycleSecond", "Cycle", "remote"),
        ("Orders.inLambda", "Https", "remote"),
        ("Orders.singleton", "Gateway", "remote"),
        ("Orders.staticClient", "Https", "remote"),
        ("Orders.staticConnection", "Rows", "database"),
        ("Orders.staticInterface", "Stores", "database"),
        ("Orders.throughAccessor", "Https", "remote"),
        ("Orders.throughHelper", "Https", "remote"),
    ]
    .map(|(method, holder, kind)| (method.to_string(), holder.to_string(), kind.to_string()));
    assert_eq!(found, expected, "{found:?}");
}
