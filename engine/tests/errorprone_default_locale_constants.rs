//! DefaultLocale sees a format string that javac folds from a string and a non-string constant.
use std::process::Command;

fn lines(source: &str) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-default-locale-{}", std::process::id()));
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
    let mut rows: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["file"]
                .as_str()
                .is_some_and(|file| file.ends_with("Cases.java"))
                && finding["rule"].as_str() == Some("DefaultLocale")
        })
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    rows.sort_unstable();
    rows
}

#[test]
fn a_string_joined_with_a_numeric_constant_is_a_constant_pattern() {
    let source = "package p;
class Cases {
  static final long LONG = 5L;
  void f() {
    String.format(\"%\" + LONG + \"d\", 1);
    String.format(\"%d\", 1);
    String.format(\"%s\", 1);
  }
}
";
    assert_eq!(lines(source), vec![5, 6]);
}
