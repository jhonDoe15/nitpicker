//! TypeCompatibility on classes the class path does not have: javac knew them, so the engine must not guess they are final classes.
use std::process::Command;

fn reports(source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-unknown-compat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("Cases.java"), source).expect("source");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut rows: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "EqualsIncompatibleType")
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

const SOURCE: &str = "package p;
import com.example.First;
import com.example.Second;

class Cases {
  boolean unknownPair(First first, Second second) {
    return first.equals(second);
  }
  boolean knownPair(String text, Integer number) {
    return text.equals(number);
  }
}
";

#[test]
fn classes_missing_from_the_class_path_are_castable_to_anything() {
    let rows = reports(SOURCE);
    let lines: Vec<u64> = rows.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, vec![10], "{rows:?}");
}
