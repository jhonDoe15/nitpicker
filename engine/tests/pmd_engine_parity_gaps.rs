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
    let all: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(path).expect("rules")).expect("json");
    serde_json::Value::Array(
        all.into_iter()
            .filter(|rule| names.contains(&rule["name"].as_str().unwrap_or_default()))
            .collect(),
    )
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
            (
                file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                f["rule"].as_str().expect("rule").to_string(),
                f["line"].as_u64().expect("line"),
                message,
            )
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
    assert_eq!(
        found,
        vec![row(
            "p/Foo.java",
            "SingularField",
            4,
            "Perhaps 'p' could be replaced by a local variable."
        )]
    );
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
    let message =
        "Unnecessary qualifier 'threads': 'length' is already in scope because it is declared in the same package";
    assert_eq!(
        found,
        vec![row("threads/FQNTest.java", "UnnecessaryFullyQualifiedName", 5, message)]
    );
}

fn nodes(files: &[(&str, &str)], xpath: &str) -> Vec<Row> {
    let dir = temp_dir();
    write(&dir.join("src"), files);
    let rules = serde_json::json!([{ "name": "Nodes", "xpath": xpath, "message": "{0}" }]);
    let found = rows(
        &run(&dir, &dir.join("src"), &rules).expect("engine run"),
        &dir.join("src"),
    );
    let _ = std::fs::remove_dir_all(&dir);
    found
}

#[test]
fn untyped_field_wins_over_a_class_of_the_same_name() {
    let source = "package p;\nclass B {\n    Unk Math;\n    Unk java;\n    int m() { return Math.max; }\n    Object n() { return java.lang.String.CASE_INSENSITIVE_ORDER; }\n}\n";
    let found = nodes(&[("p/B.java", source)], "//VariableAccess | //TypeExpression");
    assert_eq!(
        found,
        vec![row("p/B.java", "Nodes", 5, "Math"), row("p/B.java", "Nodes", 6, "java")]
    );
}

#[test]
fn fields_after_a_lowercase_class_after_a_package() {
    let source = "package threads;\nclass T {\n    int c = threads.length.y.z;\n}\nclass length {\n    static Q y;\n}\nclass Q { int z; }\n";
    let found = nodes(
        &[("threads/T.java", source)],
        "//FieldAccess/TypeExpression/ClassType | //AmbiguousName",
    );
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
    assert_eq!(
        found,
        vec![row(
            "p/Local.java",
            "CloseResource",
            13,
            "Ensure that resources like this CustomReader object are closed after use"
        )]
    );
}

fn naming(pattern: &str) -> serde_json::Value {
    let mut rules = coded_rules(&["LocalVariableNamingConventions"]);
    rules[0]["properties"] = serde_json::json!({ "localVarPattern": { "type": "Regex", "value": pattern } });
    rules
}

const NAMES: &str = "class N {\n    void f() {\n        int \u{e9} = 1;\n        int abc = 2;\n        int ABC = 3;\n        int \u{212a} = 4;\n        int a_b = 5;\n        int x9 = 6;\n        int _ = 7;\n    }\n}\n";

fn named(pattern: &str) -> Vec<(u64, String)> {
    let dir = temp_dir();
    write(&dir.join("src"), &[("N.java", NAMES)]);
    let report = run(&dir, &dir.join("src"), &naming(pattern)).expect("engine run");
    let _ = std::fs::remove_dir_all(&dir);
    rows(&report, &dir.join("src"))
        .into_iter()
        .map(|(_, _, line, message)| (line, message))
        .collect()
}

fn reported(pattern: &str, lines: &[(u64, &str)]) -> Vec<(u64, String)> {
    lines
        .iter()
        .map(|(line, name)| {
            (
                *line,
                format!("The local variable name '{name}' doesn't match '{pattern}'"),
            )
        })
        .collect()
}

#[test]
fn case_insensitive_pattern_folds_ascii_only() {
    let pattern = "(?i)[a-z]+";
    assert_eq!(
        named(pattern),
        reported(pattern, &[(3, "\u{e9}"), (6, "\u{212a}"), (7, "a_b"), (8, "x9")])
    );
}

#[test]
fn java_only_classes_are_translated() {
    let pattern = "[\\p{Punct}\\p{Lower}]+";
    assert_eq!(
        named(pattern),
        reported(pattern, &[(3, "\u{e9}"), (5, "ABC"), (6, "\u{212a}"), (8, "x9")])
    );
    let pattern = "\\p{IsAlphabetic}+";
    assert_eq!(named(pattern), reported(pattern, &[(7, "a_b"), (8, "x9")]));
}

#[test]
fn pattern_the_engine_cannot_match_as_java_leaves_the_run_to_pmd() {
    let dir = temp_dir();
    write(&dir.join("src"), &[("N.java", NAMES)]);
    let status = run(&dir, &dir.join("src"), &naming("\\p{InGreek}+")).expect_err("engine refuses");
    assert_eq!(status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn escaped_line_break_in_line_comment_hands_the_file_back() {
    let dir = temp_dir();
    let escape = format!("{}u000a", '\\');
    write(
        &dir.join("src"),
        &[
            ("A.java", &format!("class A {{ void f(){{ // c {escape} g(); }} }}\n")),
            ("B.java", "class B { void f() { g(); } }\n"),
        ],
    );
    let rules = serde_json::json!([{ "name": "Calls", "xpath": "//MethodCall", "message": "call" }]);
    let report = run(&dir, &dir.join("src"), &rules).expect("engine run");
    let handed: Vec<&str> = report["handBacks"]
        .as_array()
        .expect("hand backs")
        .iter()
        .filter_map(|back| back["file"].as_str())
        .collect();
    assert_eq!(handed, vec![dir.join("src/A.java").display().to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn linked_source_folder_is_walked() {
    let dir = temp_dir();
    let sources = dir.join("src/main/java");
    write(
        &sources,
        &[("demo/Left.java", "package demo;\nclass Left { void f() { g(); } }\n")],
    );
    write(
        &dir,
        &[(
            "shared/more/Right.java",
            "package demo.more;\nclass Right { void f() { g(); } }\n",
        )],
    );
    std::os::unix::fs::symlink("../../../../shared/more", sources.join("demo/more")).expect("link");
    let rules = serde_json::json!([{ "name": "Calls", "xpath": "//MethodCall", "message": "call" }]);
    let found = rows(&run(&dir, &sources, &rules).expect("engine run"), &sources);
    assert_eq!(
        found,
        vec![
            row("demo/Left.java", "Calls", 2, "call"),
            row("demo/more/Right.java", "Calls", 2, "call")
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn annotation_values_do_not_count_toward_duplicate_literals() {
    let source = r#"class Bindings {
    @Names({"owner", "periodDays", "periodDays"}) String a;
    @Names(value = {"owner", "periodDays", "periodDays"}) String b;
    String[] keys = {"owner", "owner", "owner", "owner"};
}"#;
    assert_eq!(
        coded(&[("Bindings.java", source)], &["AvoidDuplicateLiterals"]),
        vec![row(
            "Bindings.java",
            "AvoidDuplicateLiterals",
            4,
            "The String literal \"owner\" appears 4 times in this file; the first occurrence is on line 4"
        ),]
    );
}

#[test]
fn enum_arguments_do_not_count_toward_duplicate_literals() {
    let source = r#"enum Kind {
    SMALL("box"), MEDIUM("box"), LARGE("box"), HUGE("box") {
        String label() { return "box"; }
    };
    Kind(String value) {}
    String key = "box";
    String[] keys() { return new String[]{"box", "box"}; }
}"#;
    assert_eq!(
        coded(&[("Kind.java", source)], &["AvoidDuplicateLiterals"]),
        vec![row(
            "Kind.java",
            "AvoidDuplicateLiterals",
            3,
            "The String literal \"box\" appears 4 times in this file; the first occurrence is on line 3"
        ),]
    );
}

#[test]
fn only_message_fragments_are_excluded_from_duplicate_literals() {
    let source = r#"class Export {
    void run(org.slf4j.Logger audit, int id) {
        audit.info("export " + id + ", took " + id, "data");
        audit.warn("export " + id + ", took " + id, "data");
        audit.info("export " + id + ", took " + id);
        audit.warn("export " + id + ", took " + id);
        log.info("done");
        log.warn("done");
        log.info("done");
        log.warn("done");
        audit.info("export " + lookup("data"));
        other.info("data");
    }
}"#;
    let logger = "package org.slf4j; public interface Logger { void info(String s, Object... args); void warn(String s, Object... args); }";
    let files = [("Export.java", source), ("org/slf4j/Logger.java", logger)];
    assert_eq!(
        coded(&files, &["AvoidDuplicateLiterals"]),
        vec![row(
            "Export.java",
            "AvoidDuplicateLiterals",
            3,
            "The String literal \"data\" appears 4 times in this file; the first occurrence is on line 3"
        ),]
    );
}
