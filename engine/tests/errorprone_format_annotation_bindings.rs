//! FormatStringAnnotation where the format string is a pattern binding, a record component or a for-loop variable:
//! Error Prone treats a pattern binding as not a local, a record field as a field and a for-loop variable as a local.
use std::process::Command;

const FIXTURES: &str = "tests/fixtures/errorprone/com/google/errorprone/annotations";

fn reports(source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-engine-format-annotation-bindings-{}",
        std::process::id()
    ));
    let annotations = dir.join("com/google/errorprone/annotations");
    std::fs::create_dir_all(&annotations).expect("folder");
    for stub in ["FormatMethod.java", "FormatString.java"] {
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(FIXTURES)
                .join(stub),
            annotations.join(stub),
        )
        .expect("stub");
    }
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
        .filter(|finding| {
            finding["file"]
                .as_str()
                .is_some_and(|file| file.ends_with("Cases.java"))
                && finding["rule"] == "FormatStringAnnotation"
        })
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
import com.google.errorprone.annotations.FormatMethod;
import com.google.errorprone.annotations.FormatString;

class Cases {
  @FormatMethod static void log(@FormatString String f, Object... args) {}

  static void binding(Object o) {
    if (o instanceof String s && s.length() > 1) { log(s); }
  }
  static void reassigned(Object o) {
    if (o instanceof String s) { s = \"x\"; log(s); }
  }
  static void switched(Object o) {
    switch (o) {
      case String s -> log(s);
      default -> {}
    }
  }
  static void negated(Object o) {
    if (!(o instanceof String t)) { return; }
    log(t);
  }
  record R(String s) {
    R { log(s); }
    void m() { log(s); log(this.s); }
  }
  static void loop() {
    for (String s = \"%s\"; ; s = \"x\") { log(s, 1); break; }
  }
  static void annotated(String p) {
    final @SuppressWarnings(\"x\") String l = p; log(l, 1);
  }
}
";

const NOT_LOCAL: &str = "Variables used as format strings that are not local variables must be compile time constants.";

#[test]
fn bindings_record_components_and_for_variables_report_like_javac() {
    let rows = reports(SOURCE);
    let at = |line: u64| {
        rows.iter()
            .filter(|(found, _)| *found == line)
            .map(|(_, message)| message.as_str())
            .collect::<Vec<_>>()
    };
    assert!(at(9)[0].contains(NOT_LOCAL), "{rows:?}");
    assert!(
        at(12)[0].contains("All variables passed as @FormatString must be final or effectively final"),
        "{rows:?}"
    );
    assert!(at(16)[0].contains(NOT_LOCAL), "{rows:?}");
    assert!(at(22)[0].contains(NOT_LOCAL), "{rows:?}");
    assert!(
        at(25)[0].contains("Format strings must be compile time constants or parameters annotated @FormatString: s"),
        "{rows:?}"
    );
    assert!(
        at(26).len() == 2 && at(26).iter().all(|message| message.contains(NOT_LOCAL)),
        "{rows:?}"
    );
    assert!(at(29).is_empty(), "{rows:?}");
    assert!(
        at(32)[0].contains("Invalid format string assignment: @SuppressWarnings(value = \"x\")\nfinal String l = p"),
        "{rows:?}"
    );
}
