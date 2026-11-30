//! Regression tests for UR_UNINIT_READ parity with SpotBugs 4.9.8's `FindUninitializedGet`
//! unread-field priority handling (issue #2772).
use std::process::Command;

fn uninit_findings(source: &str, name: &str) -> Vec<(u64, u64, String, String)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-tail-uninit-{name}-{}-{run}", std::process::id()));
    let pkg = dir.join("p");
    std::fs::create_dir_all(&pkg).expect("temp fixture dir");
    std::fs::write(pkg.join("V.java"), source).expect("write fixture");
    let out = dir.join("report.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("UR_UNINIT_READ"))
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["priority"].as_u64().expect("priority"),
                finding["message"].as_str().expect("message").to_string(),
                finding["symbol"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

#[test]
fn issue_2772_inner_ctor_with_outer_param_and_unread_self_assign_reports_nothing() {
    let source = "\
package p;
public class V {
    int g;
    class I {
        int f;
        I(V w, long u) { this.f = this.f; g = 1; }
    }
}
";
    let findings = uninit_findings(source, "outer_param_unread");
    assert!(findings.is_empty(), "expected no UR_UNINIT_READ, got {findings:?}");
}

#[test]
fn inner_ctor_with_string_param_and_unread_self_assign_reports_nothing() {
    let source = "\
package p;
public class V {
    int g;
    class I {
        int f;
        I(String w, long u) { this.f = this.f; g = 1; }
    }
}
";
    let findings = uninit_findings(source, "string_param_unread");
    assert!(findings.is_empty(), "expected no UR_UNINIT_READ, got {findings:?}");
}

#[test]
fn inner_ctor_with_read_field_still_reports_ur_uninit_read() {
    let source = "\
package p;
public class V {
    int g;
    class I {
        int f;
        I(V w, long u) { this.f = this.f; g = 1; }
        I(String w, long u) { this.f = this.f; g = 1; }
        int r() { return f; }
    }
}
";
    let findings = uninit_findings(source, "read_field");
    assert_eq!(
        findings,
        vec![
            (6, 2, "Uninitialized read of f in new p.V$I(V, V, long)".to_string(), "member:p.V$I.f".to_string()),
            (7, 2, "Uninitialized read of f in new p.V$I(V, String, long)".to_string(), "member:p.V$I.f".to_string()),
        ]
    );
}

#[test]
fn unread_self_assign_with_matching_param_reports_at_priority_two() {
    let unread_source = "\
package p;
public class V {
    class I {
        int f;
        I(int v) { this.f = this.f; }
    }
}
";
    let unread = uninit_findings(unread_source, "matching_param_unread");
    assert_eq!(
        unread,
        vec![(5, 2, "Uninitialized read of f in new p.V$I(V, int)".to_string(), "variable:new p.V$I(V, int)#v".to_string())]
    );

    let read_source = "\
package p;
public class V {
    class I {
        int f;
        I(int v) { this.f = this.f; }
        int r() { return f; }
    }
}
";
    let read = uninit_findings(read_source, "matching_param_read");
    assert_eq!(
        read,
        vec![(5, 1, "Uninitialized read of f in new p.V$I(V, int)".to_string(), "variable:new p.V$I(V, int)#v".to_string())]
    );
}

#[test]
fn non_self_assign_read_in_ctor_still_reports() {
    let source = "\
package p;
public class V {
    int g;
    class I {
        int f;
        I(V w, long u) { g = this.f; }
    }
}
";
    let findings = uninit_findings(source, "non_self_assign");
    assert_eq!(
        findings,
        vec![(6, 2, "Uninitialized read of f in new p.V$I(V, V, long)".to_string(), "member:p.V$I.f".to_string())]
    );
}
