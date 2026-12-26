//! UnnecessarySemicolon on an empty statement that follows a `switch` statement, as Error Prone 2.50.0 reports it.
use std::process::Command;

fn semicolon_rows(source: &str) -> Vec<(u64, u64)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-semicolon-switch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("Semi.java"), source).expect("source");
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
    let mut rows: Vec<(u64, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "UnnecessarySemicolon")
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
            )
        })
        .collect();
    rows.sort_unstable();
    rows
}

const SOURCE: &str = "class Semi {
  void f(int i) {
    switch (i) {
      default:
        break;
    }
    ;
  }
}
";

#[test]
fn an_empty_statement_after_a_switch_is_reported() {
    assert_eq!(semicolon_rows(SOURCE), vec![(7, 5)]);
}
