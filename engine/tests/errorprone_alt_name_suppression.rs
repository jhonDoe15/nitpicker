//! `@SuppressWarnings` with an Error Prone alt name (`altNames`, such as javac's `fallthrough`) suppresses the check.
use std::process::Command;

fn rows(source: &str, rule: &str) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-alt-name-{rule}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("A.java"), source).expect("source");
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
        .filter(|finding| finding["rule"] == rule)
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect()
}

fn fall_through(annotation: &str) -> String {
    format!(
        "class A {{\n  {annotation}\n  int f(int k) {{\n    int r = 0;\n    switch (k) {{\n      case 1: r++;\n      case 2: r++;\n    }}\n    return r;\n  }}\n}}\n"
    )
}

fn finally_return(annotation: &str) -> String {
    format!(
        "class A {{\n  {annotation}\n  int f() {{\n    try {{\n      return 1;\n    }} finally {{\n      return 2;\n    }}\n  }}\n}}\n"
    )
}

fn static_access(annotation: &str) -> String {
    format!(
        "class A {{\n  static int one() {{ return 1; }}\n  {annotation}\n  int f(A a) {{\n    return a.one();\n  }}\n}}\n"
    )
}

#[test]
fn fallthrough_alt_name_suppresses() {
    assert_eq!(rows(&fall_through(""), "FallThrough").len(), 1);
    assert!(rows(&fall_through("@SuppressWarnings(\"fallthrough\")"), "FallThrough").is_empty());
    assert!(
        rows(
            &fall_through("@SuppressWarnings({\"x\", \"fallthrough\"})"),
            "FallThrough"
        )
        .is_empty()
    );
    assert_eq!(
        rows(&fall_through("@SuppressWarnings(\"unchecked\")"), "FallThrough").len(),
        1
    );
}

#[test]
fn finally_alt_name_suppresses() {
    assert_eq!(rows(&finally_return(""), "Finally").len(), 1);
    assert!(rows(&finally_return("@SuppressWarnings(\"finally\")"), "Finally").is_empty());
}

#[test]
fn static_alt_name_suppresses() {
    assert_eq!(rows(&static_access(""), "StaticQualifiedUsingExpression").len(), 1);
    assert!(
        rows(
            &static_access("@SuppressWarnings(\"static\")"),
            "StaticQualifiedUsingExpression"
        )
        .is_empty()
    );
}

fn ignored_result(annotation: &str) -> String {
    format!(
        "package p;\nclass A {{\n  int value() {{ return 1; }}\n  {annotation}\n  void f() {{\n    value();\n  }}\n}}\n"
    )
}

#[test]
fn check_return_value_alt_names_suppress() {
    assert_eq!(rows(&ignored_result(""), "CheckReturnValue").len(), 1);
    assert!(
        rows(
            &ignored_result("@SuppressWarnings(\"ResultOfMethodCallIgnored\")"),
            "CheckReturnValue"
        )
        .is_empty()
    );
    assert!(
        rows(
            &ignored_result("@SuppressWarnings(\"ReturnValueIgnored\")"),
            "CheckReturnValue"
        )
        .is_empty()
    );
}

fn ignored_trim(annotation: &str) -> String {
    format!("class A {{\n  {annotation}\n  void f(String text) {{\n    text.trim();\n  }}\n}}\n")
}

#[test]
fn return_value_ignored_alt_names_suppress() {
    assert_eq!(rows(&ignored_trim(""), "ReturnValueIgnored").len(), 1);
    assert!(
        rows(
            &ignored_trim("@SuppressWarnings(\"ResultOfMethodCallIgnored\")"),
            "ReturnValueIgnored"
        )
        .is_empty()
    );
    assert!(
        rows(
            &ignored_trim("@SuppressWarnings(\"CheckReturnValue\")"),
            "ReturnValueIgnored"
        )
        .is_empty()
    );
}
