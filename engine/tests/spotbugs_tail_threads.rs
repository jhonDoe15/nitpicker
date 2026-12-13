//! Regression tests for SpotBugs threads/atomicity tail issues (#2782, #2773).
use std::collections::BTreeSet;
use std::process::Command;

type Row = (String, u64, String);

fn analyze(name: &str, source: &str) -> BTreeSet<Row> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-tail-threads-{name}-{}-{run}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join(format!("{name}.java"));
    std::fs::write(&file, source).expect("write source");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success(), "engine failed for {name}");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["rule"]
                .as_str()
                .is_some_and(|rule| rule.starts_with("AT_"))
        })
        .map(|finding| {
            (
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect()
}

/// Issue #2782: AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE for ++ on a boxed field.
#[test]
fn issue_2782_boxed_increment_reports_nonatomic_operation() {
    let source = r#"public class X {
    int f; Integer boxed;
    void bx3() { int v = f; boxed++; f = v; }
    int readBoxed() { return boxed; }
    void sync() { synchronized (this) { } }
}
"#;
    let found = analyze("X", source);
    assert!(
        found.contains(&(
            "AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE".to_string(),
            3,
            "Operation on the \"boxed\" shared variable in \"X\" class is not atomic".to_string(),
        )),
        "expected AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE on line 3, got {found:?}"
    );
}

#[test]
fn issue_2782_boxed_variants_and_negatives() {
    let source = r#"public class BoxedVariants {
    Integer bi;
    Long bl;
    Double bd;
    Float bf;
    Short bs;
    String s;
    Integer plain;
    Integer preUsed;
    Integer postUsed;

    void incBi() { bi++; }
    void addEqBl() { bl += 10; }
    void incBd() { bd++; }
    void incBf() { bf++; }
    void incBs() { bs++; }
    void concatS() { s += "a"; }
    void setPlain() { plain = 1; }
    Integer usePre() { return ++preUsed; }
    Integer usePost() { return postUsed++; }

    void reader() {
        Object a = bi;
        Object b = bl;
        Object c = bd;
        Object d = bf;
        Object e = bs;
        Object f = s;
        Object g = plain;
        Object h = preUsed;
        Object i = postUsed;
        synchronized (this) {
            if (a == b && c == d && e == f && g == h && i == null) {}
        }
    }
}
"#;
    let found = analyze("BoxedVariants", source);
    let expected: BTreeSet<Row> = [
        (
            "AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE".to_string(),
            12,
            "Operation on the \"bi\" shared variable in \"BoxedVariants\" class is not atomic".to_string(),
        ),
        (
            "AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE".to_string(),
            13,
            "Operation on the \"bl\" shared variable in \"BoxedVariants\" class is not atomic".to_string(),
        ),
        (
            "AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE".to_string(),
            14,
            "Operation on the \"bd\" shared variable in \"BoxedVariants\" class is not atomic".to_string(),
        ),
        (
            "AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE".to_string(),
            15,
            "Operation on the \"bf\" shared variable in \"BoxedVariants\" class is not atomic".to_string(),
        ),
        (
            "AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE".to_string(),
            20,
            "Operation on the \"postUsed\" shared variable in \"BoxedVariants\" class is not atomic".to_string(),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}

/// Issue #2773: AT_STALE_THREAD_WRITE_OF_PRIMITIVE for a write through a local holding `this`.
#[test]
fn issue_2773_write_through_local_reassigned_to_this() {
    let source = r#"public class Q {
    int f, g;
    void k9() { int x = f; synchronized (this) { g = 1; } f = x; }
    void k19(Q r) { int x = f; r = this; r.f = x; }
}
"#;
    let found = analyze("Q", source);
    let expected: BTreeSet<Row> = [
        (
            "AT_STALE_THREAD_WRITE_OF_PRIMITIVE".to_string(),
            3,
            "Shared primitive variable \"f\" in one thread may not yield the value of the most recent write from another thread".to_string(),
        ),
        (
            "AT_STALE_THREAD_WRITE_OF_PRIMITIVE".to_string(),
            4,
            "Shared primitive variable \"f\" in one thread may not yield the value of the most recent write from another thread".to_string(),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}

#[test]
fn issue_2773_local_slot_zero_flow_variants_and_negatives() {
    let source = r#"public class QFlow {
    int f;
    int read() { synchronized (this) { } return f; }
    void uninitLocal() { QFlow r; r = this; r.f = 1; }
    void chainedLocal() { QFlow a = this; QFlow b = a; b.f = 1; }
    static void staticCopy(QFlow a, QFlow b) { b = a; b.f = 1; }
    void overwritten(QFlow other) { QFlow r = this; r = other; r.f = 1; }
    void conditional(QFlow r, boolean cond) { if (cond) { r = this; } r.f = 1; }
    void otherParam(QFlow r) { r.f = 1; }
}
"#;
    let found = analyze("QFlow", source);
    let msg = "Shared primitive variable \"f\" in one thread may not yield the value of the most recent write from another thread".to_string();
    let expected: BTreeSet<Row> = [
        (
            "AT_STALE_THREAD_WRITE_OF_PRIMITIVE".to_string(),
            4,
            msg.clone(),
        ),
        (
            "AT_STALE_THREAD_WRITE_OF_PRIMITIVE".to_string(),
            5,
            msg.clone(),
        ),
        ("AT_STALE_THREAD_WRITE_OF_PRIMITIVE".to_string(), 6, msg),
    ]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}
