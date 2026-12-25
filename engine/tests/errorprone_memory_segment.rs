//! MemorySegmentReferenceEquality needs a JDK that has `java.lang.foreign.MemorySegment`. The shared Error Prone rows
//! come from a JDK where the class is not yet final API, so the check has its own test here.
use std::process::Command;

fn reports(source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-memory-segment-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("Cases.java"), source).expect("source");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .arg("--errorprone-only")
        .arg("MemorySegmentReferenceEquality")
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
        .filter(|finding| finding["rule"] == "MemorySegmentReferenceEquality")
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
import java.lang.foreign.MemorySegment;

class Cases {
  boolean same(MemorySegment a, MemorySegment b) {
    return a == b;
  }
  boolean different(MemorySegment a, MemorySegment b) {
    return a != b;
  }
  boolean nullCheck(MemorySegment a) {
    return a == null || null != a;
  }
  boolean other(Object a, MemorySegment b, String s) {
    return a == b || s == \"x\";
  }
  boolean equal(MemorySegment a, MemorySegment b) {
    return a.equals(b);
  }
}
";

#[test]
fn memory_segments_compared_by_reference_are_reported() {
    let rows = reports(SOURCE);
    let lines: Vec<u64> = rows.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, vec![6, 9], "{rows:?}");
    assert!(
        rows[0]
            .1
            .contains("Do not compare MemorySegments using reference equality.")
            && rows[0].1.contains("a.equals(b)"),
        "{}",
        rows[0].1
    );
}
