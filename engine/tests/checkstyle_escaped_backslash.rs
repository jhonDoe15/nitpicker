use std::process::Command;

const SOURCE: &str = r##"package e;

class T {
  String tab = "\u0009";
  String afterEscape = "\\\u0009";
  String octal = "\011";
  String text = "\\u0009";
  String octalText = "\\011";
  String twice = "\\\\u0009";
  String both = "\\u0009 \u0009";
  char mark = '\047';
  String block = """
      \\u0009
      """;
}
"##;

#[test]
fn an_escaped_backslash_starts_no_escape_sequence() {
    let dir = std::env::temp_dir().join(format!("nitpicker-escaped-backslash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("e")).expect("dir");
    std::fs::write(dir.join("e/T.java"), SOURCE).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "Checkstyle", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["rule"]
                .as_str()
                .is_some_and(|rule| rule.contains("IllegalTokenText"))
        })
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    found.sort_unstable();
    assert_eq!(found, [4, 5, 6, 10, 11]);
}
