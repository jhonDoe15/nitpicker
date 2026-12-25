//! Regression tests: DMI_THREAD_PASSED_WHERE_RUNNABLE_EXPECTED on `super(t)`/`this(t)`, anonymous classes, casts
//! and ternaries, placed where SpotBugs places them (#2669).
use std::process::Command;

/// The `(line, symbol)` of each finding of the pattern in a single-file program.
fn found(name: &str, source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-thread-passed-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("A.java"), source).expect("write source");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut rows: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("DMI_THREAD_PASSED_WHERE_RUNNABLE_EXPECTED"))
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["data"]["symbol"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn super_and_this_constructor_calls_are_placed_at_the_current_class() {
    let source = "class C extends B {
    C(Thread t) { super(t); }
    C(Runnable r) { super(r); }
}
class D {
    D(Runnable r) { }
    D(Thread t, int n) { this(t); }
}
class B {
    B(Runnable r) { }
}
";
    let rows = found("ctor", source);
    assert_eq!(
        rows.iter().map(|(line, _)| *line).collect::<Vec<_>>(),
        vec![2, 7],
        "{rows:?}"
    );
    assert!(rows[0].1.contains("new C(Runnable)"), "{rows:?}");
    assert!(rows[1].1.contains("new D(Runnable)"), "{rows:?}");
}

#[test]
fn anonymous_classes_are_named_as_their_own_constructor() {
    let source = "public class A {
    static class Q { Q(Runnable r) { } }
    void m(Thread t) {
        new Q(t) { };
        new Thread(t) { };
    }
    static void s(Thread t) {
        new Q(t) { };
    }
}
";
    let rows = found("anonymous", source);
    let symbols: Vec<&str> = rows.iter().map(|(_, symbol)| symbol.as_str()).collect();
    assert!(
        symbols.iter().any(|symbol| symbol.contains("new A$1(A, Runnable)")),
        "{rows:?}"
    );
    assert!(
        symbols.iter().any(|symbol| symbol.contains("new A$2(A, Runnable)")),
        "{rows:?}"
    );
    assert!(
        symbols.iter().any(|symbol| symbol.contains("new A$3(Runnable)")),
        "{rows:?}"
    );
    assert!(
        !symbols
            .iter()
            .any(|symbol| symbol.contains("new Thread(Runnable)") || symbol.contains("A$Q")),
        "{rows:?}"
    );
}

#[test]
fn anonymous_thread_is_not_exactly_thread() {
    let source = "public class A {
    void m() {
        new Thread(new Thread() { }).start();
    }
}
";
    assert!(found("anonymous_thread", source).is_empty());
}

#[test]
fn upcast_and_ternary_still_hand_over_a_thread() {
    let source = "public class A {
    void m(Thread t, boolean c, java.util.concurrent.Executor e, Runnable r) {
        new Thread((Runnable) t).start();
        e.execute(c ? t : null);
        e.execute(c ? t : r);
        e.execute((Runnable) null);
        e.execute(c ? null : null);
    }
}
";
    let rows = found("cast_ternary", source);
    assert_eq!(
        rows.iter().map(|(line, _)| *line).collect::<Vec<_>>(),
        vec![3, 4],
        "{rows:?}"
    );
}
