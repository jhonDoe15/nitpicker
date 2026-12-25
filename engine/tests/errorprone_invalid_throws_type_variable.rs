//! InvalidThrows: `@throws T` names the type variable `T` of the method, not a class `T` in the same package.
use std::process::Command;

fn throws_rows(case: &str, files: &[(&str, &str)]) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-invalid-throws-{case}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    for (name, source) in files {
        std::fs::write(dir.join(name), source).expect("source");
    }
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
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "InvalidThrows")
        .map(|finding| finding["message"].as_str().expect("message").to_string())
        .collect()
}

const CLASS_T: &str = "class T extends Exception {}\n";

const DOCS: &str = "class Docs {
  /**
   * Summary.
   *
   * @param <T> a type
   * @throws T a type variable
   */
  <T extends Exception> void method() {}
}

class Generic<T extends Exception> {
  /**
   * Summary.
   *
   * @throws T a type variable of the class
   */
  void member() {}
}
";

#[test]
fn type_variable_wins_over_a_class_of_the_same_name() {
    let rows = throws_rows("variable", &[("T.java", CLASS_T), ("Docs.java", DOCS)]);
    assert!(rows.is_empty(), "{rows:?}");
}

#[test]
fn class_of_that_name_is_still_reported_without_a_type_variable() {
    let source = "class Plain {
  /**
   * Summary.
   *
   * @throws T a class
   */
  void method() {}
}
";
    let rows = throws_rows("class", &[("T.java", CLASS_T), ("Plain.java", source)]);
    assert_eq!(rows.len(), 1, "{rows:?}");
}
