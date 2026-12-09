//! Regression tests for PMD engine parity gaps (#3148 #3149 #3170 #3171 #3193 #3194). Expected rows are what
//! PMD 7.16.0 reports on the same sources (at its default Java version, where `_` is an unnamed variable).
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

type Row = (String, String, u64, String);

fn temp_dir() -> PathBuf {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-pmd-gaps-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write(dir: &Path, files: &[(&str, &str)]) {
    for (name, content) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create parent dir");
        std::fs::write(&path, content).expect("write java fixture");
    }
}

fn coded_rules(names: &[&str]) -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rules/coded.json");
    let all: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(path).expect("rules")).expect("json");
    serde_json::Value::Array(all.into_iter().filter(|rule| names.contains(&rule["name"].as_str().unwrap_or_default())).collect())
}

/// Runs the engine on `sources` with a rule list; the report, or the exit status when the run fails.
fn run(dir: &Path, sources: &Path, rules: &serde_json::Value) -> Result<serde_json::Value, std::process::ExitStatus> {
    let (out, rules_path) = (dir.join("out.json"), dir.join("rules.json"));
    std::fs::write(&rules_path, rules.to_string()).expect("write rules");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(sources)
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(&rules_path)
        .output()
        .expect("run nitpicker-engine");
    if !output.status.success() {
        return Err(output.status);
    }
    Ok(serde_json::from_str(&std::fs::read_to_string(&out).expect("read report")).expect("parse json"))
}

fn rows(report: &serde_json::Value, sources: &Path) -> Vec<Row> {
    let prefix = format!("{}/", sources.display());
    let mut rows: Vec<Row> = report["findings"]
        .as_array()
        .expect("findings array")
        .iter()
        .map(|f| {
            let file = f["file"].as_str().expect("file");
            let message = f["message"].as_str().unwrap_or_default().to_string();
            (file.strip_prefix(&prefix).unwrap_or(file).to_string(), f["rule"].as_str().expect("rule").to_string(), f["line"].as_u64().expect("line"), message)
        })
        .collect();
    rows.sort();
    rows
}

fn coded(files: &[(&str, &str)], names: &[&str]) -> Vec<Row> {
    let dir = temp_dir();
    let sources = dir.join("src");
    write(&sources, files);
    let report = run(&dir, &sources, &coded_rules(names)).expect("engine run");
    let found = rows(&report, &sources);
    let _ = std::fs::remove_dir_all(&dir);
    found
}

fn row(file: &str, rule: &str, line: u64, message: &str) -> Row {
    (file.to_string(), rule.to_string(), line, message.to_string())
}

#[test]
fn field_with_unresolved_type_before_a_dot_is_a_variable() {
    let source = "package p;\n\npublic class Foo {\n    private Person p;\n\n    public void set(String name) {\n        p = new Person();\n        p.name = name;\n    }\n}\n";
    let found = coded(&[("p/Foo.java", source)], &["SingularField"]);
    assert_eq!(found, vec![row("p/Foo.java", "SingularField", 4, "Perhaps 'p' could be replaced by a local variable.")]);
}

#[test]
fn record_component_with_unresolved_type_before_a_dot_is_a_variable() {
    let source = "package p;\n\nrecord R(Person p) {\n    String n() {\n        return p.name;\n    }\n}\n";
    let dir = temp_dir();
    write(&dir.join("src"), &[("p/R.java", source)]);
    let rules = serde_json::json!([{ "name": "Ambiguous", "xpath": "//AmbiguousName", "message": "ambiguous" }]);
    let report = run(&dir, &dir.join("src"), &rules).expect("engine run");
    assert_eq!(rows(&report, &dir.join("src")), Vec::<Row>::new());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lowercase_class_after_a_package_is_a_type() {
    let source = "package threads;\n\npublic class FQNTest {\n    public static void main(String[] args) {\n        int i = threads.length.foo;\n    }\n}\n\nclass length {\n    static int foo;\n}\n";
    let found = coded(&[("threads/FQNTest.java", source)], &["UnnecessaryFullyQualifiedName"]);
    let message = "Unnecessary qualifier 'threads': 'length' is already in scope because it is declared in the same package";
    assert_eq!(found, vec![row("threads/FQNTest.java", "UnnecessaryFullyQualifiedName", 5, message)]);
}

fn nodes(files: &[(&str, &str)], xpath: &str) -> Vec<Row> {
    let dir = temp_dir();
    write(&dir.join("src"), files);
    let rules = serde_json::json!([{ "name": "Nodes", "xpath": xpath, "message": "{0}" }]);
    let found = rows(&run(&dir, &dir.join("src"), &rules).expect("engine run"), &dir.join("src"));
    let _ = std::fs::remove_dir_all(&dir);
    found
}

#[test]
fn untyped_field_wins_over_a_class_of_the_same_name() {
    let source = "package p;\nclass B {\n    Unk Math;\n    Unk java;\n    int m() { return Math.max; }\n    Object n() { return java.lang.String.CASE_INSENSITIVE_ORDER; }\n}\n";
    let found = nodes(&[("p/B.java", source)], "//VariableAccess | //TypeExpression");
    assert_eq!(found, vec![row("p/B.java", "Nodes", 5, "Math"), row("p/B.java", "Nodes", 6, "java")]);
}

#[test]
fn fields_after_a_lowercase_class_after_a_package() {
    let source = "package threads;\nclass T {\n    int c = threads.length.y.z;\n}\nclass length {\n    static Q y;\n}\nclass Q { int z; }\n";
    let found = nodes(&[("threads/T.java", source)], "//FieldAccess/TypeExpression/ClassType | //AmbiguousName");
    assert_eq!(found, vec![row("threads/T.java", "Nodes", 3, "length")]);
}

#[test]
fn close_resource_names_a_local_class_by_its_simple_name() {
    let source = r#"package p;

import java.io.Reader;
import java.io.StringReader;

class Local {
    void read() throws Exception {
        class CustomReader extends StringReader {
            CustomReader(String s) {
                super(s);
            }
        }
        Reader r = new CustomReader("x");
        r.read();
    }
}
"#;
    let found = coded(&[("p/Local.java", source)], &["CloseResource"]);
    assert_eq!(found, vec![row("p/Local.java", "CloseResource", 13, "Ensure that resources like this CustomReader object are closed after use")]);
}
