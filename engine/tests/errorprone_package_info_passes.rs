//! javac analyzes a `package-info.java` that declares types twice: ReturnValueIgnored offers `var unused = ...` in the
//! first pass and only removing the line in the second.
use std::process::Command;

#[test]
fn return_value_ignored_sentence_differs_per_pass() {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-package-info-passes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(
        dir.join("package-info.java"),
        "package p;\nclass A {\n  void m(java.util.List<Integer> n) {\n    n.stream().map(x -> x + 1);\n  }\n}\n",
    )
    .expect("source");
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
    let messages: Vec<&str> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "ReturnValueIgnored")
        .map(|finding| finding["message"].as_str().expect("message"))
        .collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert!(
        messages[0].contains("var unused = n.stream().map(x -> x + 1);") && messages[0].contains("remove this line"),
        "{}",
        messages[0]
    );
    assert!(
        messages[1].ends_with("\n  Did you mean to remove this line?"),
        "{}",
        messages[1]
    );
}
