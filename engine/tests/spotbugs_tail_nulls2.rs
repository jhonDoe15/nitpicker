//! Regression tests for SpotBugs NP_NULL_ON_SOME_PATH tail issue #2757
//! (non-short-circuit null test in a loop condition).
use std::collections::BTreeSet;
use std::process::Command;

type Row = (String, String, u64, String);

fn run_spotbugs(name: &str, files: &[(&str, &str)]) -> BTreeSet<Row> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-sb-nulls2-{name}-{}-{run}", std::process::id()));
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

fn null_findings(rows: &BTreeSet<Row>) -> BTreeSet<Row> {
    rows.iter().filter(|row| row.1.starts_with("NP_")).cloned().collect()
}

#[test]
fn non_short_circuit_or_null_test_in_loop_conditions() {
    let src = r"package p;
public class Q {
    int f;
    boolean b;
    Object obj;
    volatile Object vol;

    static class Box { int value; }

    boolean E1_or_whl(Object x, int[] a, int i) { while (x == null | x.hashCode() > 0) { f++; } return true; }
    boolean reversed_or_whl(Object x) { while (null == x | x.hashCode() > 0) { f++; } return true; }
    boolean or_for(Object x) { for (; x == null | x.hashCode() > 0; ) { f++; } return true; }
    boolean or_do(Object x) { do { f++; } while (x == null | x.hashCode() > 0); return true; }
    boolean parenthesized_or_whl(Object x) { while ((x == null) | (x.hashCode() > 0)) { f++; } return true; }
    boolean nested_and_or_whl(Object x) { while (b && (x == null | x.hashCode() > 0)) { f++; } return true; }
    boolean field_deref_or_whl(Box x) { while (x == null | x.value > 0) { f++; } return true; }
    boolean member_or_whl() { while (obj == null | obj.hashCode() > 0) { f++; } return true; }
}
";
    let found = null_findings(&run_spotbugs("positives", &[("p/Q.java", src)]));
    let expected: BTreeSet<Row> = [
        (
            "p/Q.java".into(),
            "NP_NULL_ON_SOME_PATH".into(),
            10,
            "Possible null pointer dereference of x in p.Q.E1_or_whl(Object, int[], int)".into(),
        ),
        (
            "p/Q.java".into(),
            "NP_NULL_ON_SOME_PATH".into(),
            11,
            "Possible null pointer dereference of x in p.Q.reversed_or_whl(Object)".into(),
        ),
        (
            "p/Q.java".into(),
            "NP_NULL_ON_SOME_PATH".into(),
            12,
            "Possible null pointer dereference of x in p.Q.or_for(Object)".into(),
        ),
        (
            "p/Q.java".into(),
            "NP_NULL_ON_SOME_PATH".into(),
            13,
            "Possible null pointer dereference of x in p.Q.or_do(Object)".into(),
        ),
        (
            "p/Q.java".into(),
            "NP_NULL_ON_SOME_PATH".into(),
            14,
            "Possible null pointer dereference of x in p.Q.parenthesized_or_whl(Object)".into(),
        ),
        (
            "p/Q.java".into(),
            "NP_NULL_ON_SOME_PATH".into(),
            15,
            "Possible null pointer dereference of x in p.Q.nested_and_or_whl(Object)".into(),
        ),
        (
            "p/Q.java".into(),
            "NP_NULL_ON_SOME_PATH".into(),
            16,
            "Possible null pointer dereference of x in p.Q.field_deref_or_whl(Q$Box)".into(),
        ),
        (
            "p/Q.java".into(),
            "NP_NULL_ON_SOME_PATH".into(),
            17,
            "Possible null pointer dereference of Q.obj in p.Q.member_or_whl()".into(),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}

#[test]
fn non_loop_and_and_cases_do_not_report_some_path() {
    let src = r"package p;
public class N {
    int f;
    boolean b;
    volatile Object vol;

    boolean E1_and_whl(Object x) { while (x != null & x.hashCode() > 0) { f++; } return true; }
    void m11(Object x) { for (int i = 0; x != null & x.hashCode() > i; i++) { } }
    boolean E1_or_iff(Object x) { if (x == null | x.hashCode() > 0) return true; return false; }
    boolean E1_and_iff(Object x) { if (x != null & x.hashCode() > 0) return true; return false; }
    boolean E1_or_ret(Object x) { return x == null | x.hashCode() > 0; }
    boolean if_inside_loop_body(Object x) { while (b) { if (x == null | x.hashCode() > 0) return true; } return false; }
    boolean E2_or_whl(Object x) { while (x == null | b) { f++; } return true; }
    boolean already_nonnull(Object x) { f = x.hashCode(); while (x == null | x.hashCode() > 0) { f++; } return true; }
    boolean volatile_field() { while (vol == null | vol.hashCode() > 0) { f++; } return true; }
    boolean always_null(Object x) { do { x = null; } while (x == null | x.hashCode() > 0); return true; }
}
";
    let found = null_findings(&run_spotbugs("negatives", &[("p/N.java", src)]));
    let expected: BTreeSet<Row> = [(
        "p/N.java".into(),
        "NP_ALWAYS_NULL".into(),
        16,
        "Null pointer dereference of x in p.N.always_null(Object)".into(),
    )]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}

/// Once `w` and `x` are known to differ, `x == null` cannot hold and its block has no way in any more. The block is
/// left out then, and the rest of the method is still checked.
#[test]
fn block_that_turns_out_to_be_impossible_after_it_was_reached() {
    let src = r"package p;
class W {
    int m(Object w, int n, Object p) {
        Object x = w;
        int r = 0;
        while (n > 0) {
            Object y = x;
            if (n > 3) { w = p; }
            r += y.hashCode();
            if (x == null) { r += p.hashCode(); }
            n--;
        }
        String s = null;
        r += s.length();
        return r;
    }
}
";
    let found = null_findings(&run_spotbugs("withdrawn", &[("p/W.java", src)]));
    let expected: BTreeSet<Row> = [(
        "p/W.java".into(),
        "NP_ALWAYS_NULL".into(),
        14,
        "Null pointer dereference of s in p.W.m(Object, int, Object)".into(),
    )]
    .into_iter()
    .collect();
    assert_eq!(found, expected);
}
