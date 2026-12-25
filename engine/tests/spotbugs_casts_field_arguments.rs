//! Regression test for #2710: a low-priority cast of a field typed with a class type variable prints the
//! field's declared type arguments, as it does for a parameter, not the variable's bound.
use std::process::Command;

fn messages(source: &str) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("nitpicker-casts-field-args-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("H.java"), source).expect("write source");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("--spotbugs-low-priority")
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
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
        .filter(|f| f["rule"].as_str().is_some_and(|r| r.starts_with("BC_")))
        .map(|f| f["message"].as_str().expect("message").to_string())
        .collect()
}

#[test]
fn field_with_class_type_variable_prints_its_type_arguments() {
    let found = messages(
        "import java.util.*;\npublic class H<T> {\n    List<T> a;\n    void f() { ArrayList<T> x = (ArrayList<T>) a; }\n    void g(List<T> p) { ArrayList<T> y = (ArrayList<T>) p; }\n}\n",
    );
    assert!(
        found.iter().all(|m| !m.contains("List<java.lang.Object>")),
        "bound printed instead of the variable: {found:?}"
    );
    let casts: Vec<_> = found
        .iter()
        .filter(|m| m.contains("from java.util.List<T> to"))
        .collect();
    assert_eq!(casts.len(), 2, "field and parameter both print List<T>: {found:?}");
}
