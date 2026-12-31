//! Regression tests for SpotBugs DLS_DEAD_LOCAL_STORE tail issues #2728, #2755 and #2781.
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, String);

fn run_spotbugs(name: &str, files: &[(&str, &str)]) -> BTreeSet<Row> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-sb-dead2-{name}-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    for (rel, content) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent dir");
        }
        std::fs::write(&path, content).expect("write java file");
    }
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
    let prefix = format!("{}/", dir.display());
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let file = file.strip_prefix(&prefix).unwrap_or(file).to_string();
            let rule = finding["rule"].as_str().expect("rule").to_string();
            let line = finding["line"].as_u64().expect("line");
            let message = finding["message"].as_str().expect("message").to_string();
            (file, rule, line, message)
        })
        .collect()
}

fn dls(rows: &BTreeSet<Row>) -> BTreeSet<Row> {
    rows.iter().filter(|row| row.1.starts_with("DLS_")).cloned().collect()
}

/// Issue #2728: `instanceof` pattern variable with no LocalVariableTable entry must be named `$L<slot>`.
#[test]
fn issue_2728_pattern_variable_lvt_name() {
    let src = r"package p;
public class Pat {
    void use(int x) {}
    void emptyIf(Object o) {
        if (o instanceof Integer i) {}
    }
    void emptyElse(Object o) {
        if (o instanceof Integer i) {} else {}
    }
    void nonEmptyBody(Object o) {
        if (o instanceof String s) { use(1); }
    }
    void nonEmptyElse(Object o) {
        if (o instanceof Integer i) {} else { use(1); }
    }
    void andRightEmpty(Object o, boolean b) {
        if (b && o instanceof Integer i) {}
    }
    void andLeftEmpty(Object o, boolean b) {
        if (o instanceof Integer i && b) {}
    }
    void negatedEmpty(Object o) {
        if (!(o instanceof Integer i)) {}
    }
}
";
    let found = dls(&run_spotbugs("2728", &[("p/Pat.java", src)]));
    let expected: BTreeSet<Row> = [
        (
            "p/Pat.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            5,
            "Dead store to $L2 in p.Pat.emptyIf(Object)".into(),
        ),
        (
            "p/Pat.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            8,
            "Dead store to $L2 in p.Pat.emptyElse(Object)".into(),
        ),
        (
            "p/Pat.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            11,
            "Dead store to s in p.Pat.nonEmptyBody(Object)".into(),
        ),
        (
            "p/Pat.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            14,
            "Dead store to i in p.Pat.nonEmptyElse(Object)".into(),
        ),
        (
            "p/Pat.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            17,
            "Dead store to $L3 in p.Pat.andRightEmpty(Object, boolean)".into(),
        ),
        (
            "p/Pat.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            20,
            "Dead store to i in p.Pat.andLeftEmpty(Object, boolean)".into(),
        ),
        (
            "p/Pat.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            23,
            "Dead store to $L2 in p.Pat.negatedEmpty(Object)".into(),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}

/// Issue #2755 part 1: dead local store of a null-check ternary (`x == null ? true : false`).
#[test]
fn issue_2755_null_check_ternary_dead_store() {
    let src = r#"package p;
public class Cond {
    boolean a() { return true; }
    boolean b(Object x) { return x != null; }
    void m16(Object x) { boolean q = x == null ? true : false; if (x != null & x.hashCode() > 1) {} }
    void q14(Object x) { boolean i = x == null ? true : false; if (b(x) & a()) {} }
    void nonNullTernary(int n) { boolean q = n > 0 ? true : false; if (a()) {} }
    void intArms(Object x) { int i = x == null ? 1 : 2; if (a()) {} }
    void stringArms(Object x) { String r = x != null ? "a" : "b"; if (a()) {} }
}
"#;
    let found = dls(&run_spotbugs("2755-ternary", &[("p/Cond.java", src)]));
    let expected: BTreeSet<Row> = [
        (
            "p/Cond.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            5,
            "Dead store to q in p.Cond.m16(Object)".into(),
        ),
        (
            "p/Cond.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            6,
            "Dead store to i in p.Cond.q14(Object)".into(),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}

/// Issue #2755 part 2: dead local store inside an instance initializer block.
#[test]
fn issue_2755_instance_initializer_dead_store() {
    let src = r"package p;
public class A {
    Object o;
    boolean a() { return true; }
    { boolean x = a(); if (o != null & o.hashCode() > 1) System.out.println(); }
}
";
    let src_end = r"package p;
public class B {
    boolean a() { return true; }
    { boolean x = a(); }
}
";
    let src_ctors = r"package p;
public class C {
    boolean a() { return true; }
    void use() {}
    { boolean x = a(); }
    C() { use(); }
    C(int n) { this(); }
    void captured(int p) { class Q { { int k = p; } } }
}
";
    let found = dls(&run_spotbugs(
        "2755-init",
        &[("p/A.java", src), ("p/B.java", src_end), ("p/C.java", src_ctors)],
    ));
    let expected: BTreeSet<Row> = [
        (
            "p/A.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            5,
            "Dead store to x in new p.A()".into(),
        ),
        (
            "p/B.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            4,
            "Dead store to $L1 in new p.B()".into(),
        ),
        (
            "p/C.java".into(),
            "DLS_DEAD_LOCAL_STORE".into(),
            5,
            "Dead store to $L1 in new p.C()".into(),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}

/// Issue #2680: a constructor of a local class in an instance method takes the enclosing object first, as in
/// `new p.M$1LC(M, int)`.
#[test]
fn issue_2680_local_class_constructor_names_outer() {
    let src = r"package p;
public class M {
    boolean a() { return true; }
    void m() {
        class LC {
            LC(int x) { boolean y = a(); }
            boolean a() { return true; }
        }
        new LC(1);
    }
}
";
    let found = dls(&run_spotbugs("2680-local", &[("p/M.java", src)]));
    let expected: BTreeSet<Row> = [(
        "p/M.java".into(),
        "DLS_DEAD_LOCAL_STORE".into(),
        6,
        "Dead store to y in new p.M$1LC(M, int)".into(),
    )]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}

#[test]
fn dead_stores_fixtures_no_regression() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let expected_all: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected").join("spotbugs.json")).expect("expected"))
            .expect("rows");
    let fixtures_dir = root.join("fixtures").join("spotbugs");
    let mut cases: Vec<String> = std::fs::read_dir(&fixtures_dir)
        .expect("fixtures")
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.starts_with("dead_stores"))
        .collect();
    cases.sort();
    assert!(!cases.is_empty());

    let known: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("spotbugs-differences.json")).expect("differences"),
    )
    .expect("differences");
    let known_misses: BTreeSet<Row> = serde_json::from_value(known["missed"].clone()).expect("missed rows");

    let expected: BTreeSet<Row> = expected_all
        .into_iter()
        .filter(|row| row.0.starts_with("dead_stores") && !known_misses.contains(row))
        .collect();

    let mut found = BTreeSet::new();
    for name in &cases {
        let case = fixtures_dir.join(name);
        let out = std::env::temp_dir().join(format!("nitpicker-sb-dead2-reg-{name}-{}.json", std::process::id()));
        let classes = root.join("fixtures").join("spotbugs-classes").join(name);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
        cmd.arg(&case)
            .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
            .arg(&out);
        if classes.is_dir() {
            cmd.arg("--classes").arg(&classes);
        }
        let status = cmd.status().expect("engine runs");
        assert!(status.success(), "engine failed on {name}");
        let report: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
        let _ = std::fs::remove_file(&out);
        let prefix = format!("{}/", case.display());
        for finding in report["findings"].as_array().expect("findings") {
            let file = finding["file"].as_str().expect("file");
            let file = format!("{name}/{}", file.strip_prefix(&prefix).unwrap_or(file));
            let rule = finding["rule"].as_str().expect("rule").to_string();
            let line = finding["line"].as_u64().expect("line");
            let message = finding["message"].as_str().expect("message").to_string();
            found.insert((file, rule, line, message));
        }
    }

    let missed: Vec<&Row> = expected.difference(&found).collect();
    let extra: Vec<&Row> = found.difference(&expected).collect();
    assert!(
        missed.is_empty() && extra.is_empty(),
        "missed {missed:?}, extra {extra:?}"
    );
}

/// Issue #2781: a used compound assignment to a `short`, a killed `float` constant store behind a `double`
/// parameter (which SpotBugs does not take for a parameter), and an unused `instanceof` pattern variable.
#[test]
fn issue_2781_double_assignment_and_pattern_variable() {
    let src = r"package p;
public class X {
    int f;
    void d1() { int x = 0; short y = 0; x = x = y += 1; }
    void inst(Object k) { int v = f; if (k instanceof String t) { } f = v; }
    void dbl8(int a, double d, float fl) { fl = fl = 1; d = d = 1; }
    float dbl9(int a, double d, float fl) { float g0 = fl; fl = fl = 1; d = d = 1; return fl + g0; }
}
";
    let found: BTreeSet<(u64, String)> = run_spotbugs("2781", &[("p/X.java", src)])
        .into_iter()
        .filter(|row| row.1.starts_with("DLS_") || row.1.starts_with("IP_"))
        .map(|row| (row.2, row.3))
        .collect();
    let expected: BTreeSet<(u64, String)> = [
        (4, "Dead store to x in p.X.d1()"),
        (5, "Dead store to $L3 in p.X.inst(Object)"),
        (6, "Dead store to d in p.X.dbl8(int, double, float)"),
        (6, "Dead store to fl in p.X.dbl8(int, double, float)"),
        (
            6,
            "The parameter d to p.X.dbl8(int, double, float) is dead upon entry but overwritten",
        ),
        (7, "Dead store to d in p.X.dbl9(int, double, float)"),
        (
            7,
            "The parameter d to p.X.dbl9(int, double, float) is dead upon entry but overwritten",
        ),
    ]
    .into_iter()
    .map(|(line, message)| (line, message.to_string()))
    .collect();
    assert_eq!(found, expected);
}
