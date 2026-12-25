//! Regression tests for #2797: a dead store of a 0/1 ternary on a null test, no dead store for a copy of a record
//! component, and the priority of NP_ALWAYS_NULL on a null local that is thrown. Expected rows are SpotBugs 4.9.8's.
use std::collections::BTreeSet;
use std::process::Command;

type Row = (String, u64, String, u64);

fn run_spotbugs(name: &str, source: &str) -> BTreeSet<Row> {
    let dir = std::env::temp_dir().join(format!("nitpicker-sb-2797-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p")).expect("create temp dir");
    std::fs::write(dir.join("p/Case.java"), source).expect("write java file");
    let out = dir.with_extension("json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success(), "engine failed for {name}");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_dir_all(&dir);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let rule = finding["rule"].as_str().expect("rule").to_string();
            let line = finding["line"].as_u64().expect("line");
            let message = finding["message"].as_str().expect("message").to_string();
            let priority = finding["data"]["priority"].as_u64().expect("priority");
            (rule, line, message, priority)
        })
        .collect()
}

fn row(rule: &str, line: u64, message: &str, priority: u64) -> Row {
    (rule.into(), line, message.into(), priority)
}

#[test]
fn dead_store_of_a_zero_one_ternary_on_a_null_test() {
    let src = r#"package p;
public class Case {
    static class Nested {
        void m(String a) { int x = a == null ? 0 : 1; }
        void flipped(String a) { int y = a != null ? 1 : 0; }
        void other(String a) { int z = a == null ? 1 : 2; }
        void notNull(int n) { int w = n > 0 ? 0 : 1; }
    }
}
"#;
    let expected: BTreeSet<Row> = [
        row(
            "DLS_DEAD_LOCAL_STORE",
            4,
            "Dead store to x in p.Case$Nested.m(String)",
            2,
        ),
        row(
            "DLS_DEAD_LOCAL_STORE",
            5,
            "Dead store to y in p.Case$Nested.flipped(String)",
            2,
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(run_spotbugs("ternary", src), expected);
}

#[test]
fn no_dead_store_for_a_copy_of_a_record_component() {
    let src = r#"package p;
public class Case {
    record R(String n) {
        void m() { String s = n; }
    }
}
"#;
    assert_eq!(run_spotbugs("record", src), BTreeSet::new());
}

#[test]
fn thrown_null_local_is_priority_two() {
    let src = r#"package p;
public class Case {
    static class Nested {
        void m() throws Exception { Exception e = null; throw e; }
        int n() { String s = null; return s.length(); }
    }
}
"#;
    let expected: BTreeSet<Row> = [
        row(
            "NP_ALWAYS_NULL",
            4,
            "Null pointer dereference of e in p.Case$Nested.m()",
            2,
        ),
        row(
            "NP_ALWAYS_NULL",
            5,
            "Null pointer dereference of s in p.Case$Nested.n()",
            1,
        ),
        row(
            "THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION",
            4,
            "Method lists Exception in its throws clause, but it could be more specific.",
            3,
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(run_spotbugs("thrown", src), expected);
}
