//! Regression tests for PMD engine type-model parity (#2814, #2815).
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn run_pmd(files: &[(&str, &str)], rules_file: &str) -> Vec<(String, String, u64, String)> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-pmd-types-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    for (name, content) in files {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent dir");
        }
        std::fs::write(&path, content).expect("write java fixture");
    }
    let out = dir.join("out.json");
    let rules = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("rules")
        .join(rules_file);
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(&rules)
        .status()
        .expect("run nitpicker-engine");
    assert!(status.success(), "nitpicker-engine exited with {status}");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("read report")).expect("parse json");
    let prefix = format!("{}/", dir.display());
    let rows = report["findings"]
        .as_array()
        .expect("findings array")
        .iter()
        .map(|f| {
            let file = f["file"].as_str().expect("file");
            (
                file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                f["rule"].as_str().expect("rule").to_string(),
                f["line"].as_u64().expect("line"),
                f["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    rows
}

#[test]
fn confusing_varargs_prints_component_type_annotations_and_type_variables() {
    let source = r#"package p;
import java.lang.annotation.*;
import java.util.*;
@Target(ElementType.TYPE_USE) @interface A {}
@Target(ElementType.TYPE_USE) @interface B {}
@Target(ElementType.TYPE_USE) @interface TU {}
@Target(ElementType.TYPE_USE) @interface TV {}
class C<T> {
    C() { b(null); g(null); d(null); e(null); }
    public void b(@A String @B ... x) {}
    public void g(@A List<String> @B ... x) {}
    public void d(@TU String @TV [] @TU ... x) {}
    public void e(@TU T... x) {}
    static void sub(C<String> c) { c.e(null); }
}
"#;
    let findings: Vec<(u64, String)> = run_pmd(&[("p/C.java", source)], "coded.json")
        .into_iter()
        .filter(|(_, rule, _, _)| rule == "ConfusingArgumentToVarargsMethod")
        .map(|(_, _, line, msg)| (line, msg))
        .collect();
    assert_eq!(
        findings,
        vec![
            (9, "Unclear if a varargs or non-varargs call is intended. Cast to @A String or @A String[] to clarify intent.".to_string()),
            (9, "Unclear if a varargs or non-varargs call is intended. Cast to @A List<String> or @A List<String>[] to clarify intent.".to_string()),
            (9, "Unclear if a varargs or non-varargs call is intended. Cast to @TU String@TU [] or @TU String@TU [][] to clarify intent.".to_string()),
            (9, "Unclear if a varargs or non-varargs call is intended. Cast to @TU T or @TU T[] to clarify intent.".to_string()),
            (14, "Unclear if a varargs or non-varargs call is intended. Cast to String or String[] to clarify intent.".to_string()),
        ]
    );
}

#[test]
fn close_resource_super_captures_intersections_chains_copies_arrays_and_conditionals() {
    let source = r#"package p;
import java.io.*;
import java.util.*;
import java.util.function.*;
class Captures {
    static class Cmp<T extends Comparable<T> & Closeable> { T get() { return null; } }
    static class Arr<T extends Closeable> { T[] arr() { return null; } List<T> list() { return null; } T get() { return null; } }
    static class Box<T extends Closeable> { T get() { return null; } }
    void cmp(Cmp<? super FileInputStream> s) { var c = s.get(); }
    void list(Arr<? super FileInputStream> s) { var c = s.list().get(0); }
    void copyVar(Box<? super FileInputStream> s) { var c = s.get(); var d = c; }
    void copyTyped(Box<? super FileInputStream> s) { var c = s.get(); Closeable d = c; }
    void assign(Box<? super FileInputStream> s) { Closeable c; c = s.get(); }
    void arr(Arr<? super FileInputStream> s) { var c = s.arr()[0]; }
    void cond(Box<? super FileInputStream> s) { var c = true ? s.get() : null; }
    void unboundedCond(Supplier<? super InputStream> s) { var c = true ? s.get() : null; }
    void unboundedCopy(Supplier<? super InputStream> s) { var c = s.get(); var d = c; }
}
"#;
    let findings: Vec<(u64, String)> = run_pmd(&[("p/Captures.java", source)], "coded.json")
        .into_iter()
        .filter(|(_, rule, _, _)| rule == "CloseResource")
        .map(|(_, _, line, msg)| (line, msg))
        .collect();
    assert_eq!(
        findings,
        vec![
            (
                9,
                "Ensure that resources like this c object are closed after use".to_string()
            ),
            (
                10,
                "Ensure that resources like this c object are closed after use".to_string()
            ),
            (
                11,
                "Ensure that resources like this c object are closed after use".to_string()
            ),
            (
                11,
                "Ensure that resources like this Closeable object are closed after use".to_string()
            ),
            (
                12,
                "Ensure that resources like this c object are closed after use".to_string()
            ),
            (
                12,
                "Ensure that resources like this Closeable object are closed after use".to_string()
            ),
            (
                13,
                "Ensure that resources like this Closeable object are closed after use".to_string()
            ),
            (
                14,
                "Ensure that resources like this c object are closed after use".to_string()
            ),
            (
                15,
                "Ensure that resources like this c object are closed after use".to_string()
            ),
        ]
    );
}

#[test]
fn type_is_checks_bound_of_type_variable_bounded_by_local_class() {
    let source = r#"package p;
class LocalBound {
    void m() {
        class L1 {}
        class G<T extends L1> {
            T f;
            void g(T a) { if (a == f) {} }
        }
    }
}
"#;
    let findings: Vec<u64> = run_pmd(&[("p/LocalBound.java", source)], "all.json")
        .into_iter()
        .filter(|(_, rule, _, _)| rule == "CompareObjectsWithEquals")
        .map(|(_, _, line, _)| line)
        .collect();
    assert_eq!(findings, vec![7]);
}

#[test]
fn constructor_calls_overridable_marks_unresolved_top_level_parameter_types() {
    let source = r#"package p;
class UnresParams {
    UnresParams() { a1(null); a2(null); }
    public void a1(Unres x) {}
    public void a2(Unres<String> x) {}
}
"#;
    let findings: Vec<(u64, String)> = run_pmd(&[("p/UnresParams.java", source)], "coded.json")
        .into_iter()
        .filter(|(_, rule, _, _)| rule == "ConstructorCallsOverridableMethod")
        .map(|(_, _, line, msg)| (line, msg))
        .collect();
    assert_eq!(
        findings,
        vec![
            (
                3,
                "Overridable method called during object construction: UnresParams.a1(*Unres) ".to_string()
            ),
            (
                3,
                "Overridable method called during object construction: UnresParams.a2(*Unres<String>) ".to_string()
            ),
        ]
    );
}

#[test]
fn anonymous_class_of_qualified_creation_extends_the_member_class_of_the_outer_type() {
    let holder = "package p;\npublic class Holder { public class Inner { public void member() {} } }\n";
    let other = "package other;\npublic class Inner {}\n";
    let source = r#"package p;
import other.Inner;
class Use {
    Object make(Holder holder) {
        return holder.new Inner() {
            @Override public String toString() { member(); return "x"; }
        };
    }
}
"#;
    let rows = run_pmd(
        &[
            ("p/Holder.java", holder),
            ("other/Inner.java", other),
            ("p/Use.java", source),
        ],
        "types.json",
    );
    let lines = |rule: &str| -> Vec<u64> {
        rows.iter()
            .filter(|(_, name, _, _)| name == rule)
            .map(|(_, _, line, _)| *line)
            .collect()
    };
    assert_eq!(lines("AnonOfHolderInner"), vec![6]);
    assert!(lines("AnonOfOtherInner").is_empty());
}
