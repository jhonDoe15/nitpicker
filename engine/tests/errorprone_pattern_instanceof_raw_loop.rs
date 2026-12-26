//! PatternMatchingInstanceof on a raw `instanceof` whose raw cast is the iterable of an enhanced `for`: Error Prone
//! does not report it, while a raw cast used as a method receiver is still reported.
use std::process::Command;

fn pattern_lines(source: &str) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-pmi-raw-loop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("Counts.java"), source).expect("source");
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
    let mut lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "PatternMatchingInstanceof")
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort_unstable();
    lines
}

const SOURCE: &str = "package p;
import java.util.List;

public final class Counts {
  static int walk(Object mapping) {
    int count = 0;
    if (mapping instanceof List) {
      for (Object item : (List) mapping) {
        count = count + walk(item);
      }
    }
    return count;
  }
  static int size(Object mapping) {
    if (mapping instanceof List) {
      return ((List) mapping).size();
    }
    return 0;
  }
}
";

#[test]
fn raw_cast_iterated_by_a_for_loop_is_not_reported() {
    assert_eq!(pattern_lines(SOURCE), vec![15]);
}
