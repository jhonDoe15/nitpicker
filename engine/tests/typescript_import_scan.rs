//! The engine's import scan against the structure analyzer's sibling scan in Node (`preProcessFile` and two regular
//! expressions). The expected answers come from `parity/typescript-import-scan-expected.mts`.
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).expect("read")).expect("json")
}

#[test]
fn the_engine_scans_imports_as_the_node_sibling_scan_does() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let cases = read(&tests.join("fixtures").join("typescript-import-scan.json"));
    let expected = read(&tests.join("expected").join("typescript-import-scan.json"));
    let work = std::env::temp_dir().join(format!("nitpicker-engine-import-scan-{}", std::process::id()));
    std::fs::create_dir_all(&work).expect("folder");
    let cases = cases.as_object().expect("cases");
    let mut list = String::new();
    for (index, (name, text)) in cases.iter().enumerate() {
        let file = work.join(format!("{index}.ts"));
        std::fs::write(&file, text.as_str().expect("text")).expect("write");
        let _ = writeln!(list, "{}\t{name}", file.display());
    }
    let _ = writeln!(list, "{}\tmissing", work.join("missing.ts").display());
    std::fs::write(work.join("surrogate.ts"), "import '\\ud800';\n").expect("write");
    let _ = writeln!(list, "{}\tsurrogate", work.join("surrogate.ts").display());
    std::fs::write(work.join("files.tsv"), list).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-import-scan", "--files"])
        .arg(work.join("files.tsv"))
        .output()
        .expect("engine runs");
    std::fs::remove_dir_all(&work).ok();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let lines: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).expect("json line"))
        .collect();
    for line in &lines {
        let name = line["file"].as_str().expect("file");
        if name == "missing" {
            assert_eq!(line["missing"], json!(true));
            continue;
        }
        if name == "surrogate" {
            assert!(line["unread"].is_string(), "a lone surrogate is handed back: {line}");
            continue;
        }
        let found = json!({"imports": line["imports"], "reexports": line["reexports"]});
        assert_eq!(found, expected[name], "case {name}");
        assert!(
            line["size"].is_u64() && line["mtime"].is_string(),
            "case {name} has a stamp"
        );
    }
    assert_eq!(lines.len(), cases.len() + 2);
}
