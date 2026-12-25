//! `DM_DEFAULT_ENCODING` leaves alone the ASCII constant bytes `errorprone/DefaultCharset` does (#5139).
use std::process::Command;

const SOURCE: &str = r#"
package p;

public class T {
  void constants() {
    "x".getBytes();
    new String(/* bytes */ "plain".getBytes());
  }

  void variable(String given) {
    "y".getBytes();
    given.getBytes(); // reported
  }

  void built(byte[] read) {
    new String(read); // reported
  }

  void accented() {
    "caf\u00e9".getBytes(); // reported
  }
}
"#;

fn found(mode: &[&str]) -> Vec<u64> {
    let root = std::env::temp_dir().join(format!("nitpicker-dm-ascii-{}-{}", std::process::id(), mode.len()));
    std::fs::create_dir_all(root.join("p")).expect("dir");
    std::fs::write(root.join("p/T.java"), SOURCE).expect("write");
    let out = root.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .args(mode)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let _ = std::fs::remove_dir_all(&root);
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let mut lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "DM_DEFAULT_ENCODING")
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort_unstable();
    lines
}

#[test]
fn constant_bytes_are_left_alone() {
    let numbered = SOURCE.lines().zip(1u64..);
    let marked: Vec<u64> = numbered
        .filter(|(line, _)| line.ends_with("// reported"))
        .map(|(_, at)| at)
        .collect();
    assert_eq!(found(&[]), marked);
}

#[test]
fn spotbugs_exact_still_reports_them() {
    let exact = found(&["--spotbugs-exact"]);
    assert!([6, 7, 11].iter().all(|line| exact.contains(line)), "{exact:?}");
}
