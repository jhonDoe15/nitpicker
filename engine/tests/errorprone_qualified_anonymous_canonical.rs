//! NonCanonicalType on a qualified anonymous class creation, as Error Prone 2.50.0 reports it.
use std::process::Command;

fn canonical_findings(source: &str) -> Vec<(u64, u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-qualified-anonymous-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("C.java"), source).expect("source");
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
    let mut rows: Vec<(u64, u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "NonCanonicalType")
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

const SOURCE: &str = "class A {
  class B {
    String s;
    B(String s) { this.s = s; }
  }
}

class C {
  class D {
    A a;

    A.B test(String s) {
      return a.new B(s) {};
    }
  }
}
";

#[test]
fn a_qualified_anonymous_creation_is_reported_with_the_qualified_fix() {
    let rows = canonical_findings(SOURCE);
    assert!(!rows.is_empty(), "no finding");
    for (line, column, message) in &rows {
        assert_eq!((*line, *column), (13, 20));
        assert!(message.starts_with("[NonCanonicalType] The type `B` was referred to by the non-canonical name `A.B`. This may be misleading."), "{message}");
        assert!(message.contains("return a.new A.B(s) {};"), "{message}");
    }
}
