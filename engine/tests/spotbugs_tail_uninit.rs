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
        .filter(|finding| finding["rule"].as_str() == Some("UR_UNINIT_READ"))
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["data"]["priority"].as_u64().expect("priority"),
                finding["message"].as_str().expect("message").to_string(),
                finding["data"]["symbol"].as_str().unwrap_or_default().to_string(),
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
            (
                6,
                2,
                "Uninitialized read of f in new p.V$I(V, V, long)".to_string(),
                "member:p.V$I.f".to_string()
            ),
            (
                7,
                2,
                "Uninitialized read of f in new p.V$I(V, String, long)".to_string(),
                "member:p.V$I.f".to_string()
            ),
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
        vec![(
            5,
            2,
            "Uninitialized read of f in new p.V$I(V, int)".to_string(),
            "variable:new p.V$I(V, int)#v".to_string()
        )]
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
        vec![(
            5,
            1,
            "Uninitialized read of f in new p.V$I(V, int)".to_string(),
            "variable:new p.V$I(V, int)#v".to_string()
        )]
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
        vec![(
            6,
            2,
            "Uninitialized read of f in new p.V$I(V, V, long)".to_string(),
            "member:p.V$I.f".to_string()
        )]
    );
}

#[test]
fn issue_2780_anonymous_class_with_reader_reports_ur_uninit_read() {
    let source = "\
package p;
public class V {
    void anon() { new Object() { int af; int r() { return af; } { af = af; } }; }
    void unread() { new Object() { int bf; { bf = bf; } }; }
}
";
    let findings = uninit_findings(source, "anonymous");
    assert_eq!(
        findings,
        vec![(
            3,
            2,
            "Uninitialized read of af in new p.V$1(V)".to_string(),
            "member:p.V$1.af".to_string()
        )]
    );
}

#[test]
fn issue_2780_enum_and_varargs_inner_self_assign_report_nothing() {
    let source = "\
package p;
public class V {
    enum E { A; int x; E() { x = x; } }
    class In { int[] g; In(int[]... z) { g = g; } }
}
";
    let findings = uninit_findings(source, "enum_inner");
    assert!(findings.is_empty(), "expected no UR_UNINIT_READ, got {findings:?}");
}

/// SpotBugs 4.9.8 reports this read too: the captured variable only adds a parameter to the constructor javac writes.
#[test]
fn issue_2780_anonymous_class_capturing_a_variable_reports_ur_uninit_read() {
    let source = "\
package p;
public class V {
    void anon(Boolean a) { new Object() { Boolean w; boolean x = w == a; }; }
}
";
    let findings = uninit_findings(source, "anonymous_capture");
    assert_eq!(
        findings,
        vec![(
            3,
            2,
            "Uninitialized read of w in new p.V$1(V, Boolean)".to_string(),
            "member:p.V$1.w".to_string()
        )]
    );
}

/// An annotation element named like a field (`@Label(kind = ...)`) is no read of the field; a read of the same
/// field in the constructor before it is written still is.
#[test]
fn annotation_element_names_are_not_reads_of_fields() {
    let source = "\
package p;
public class V {
    @interface Label { String kind() default \"\"; String title() default \"\"; }
    @Label(kind = \"list\")
    public String tree;
    public String kind = getClass().getSimpleName();
    static class Item {
        @Label(title = \"Title\")
        String title;
    }
    static class Pair {
        @Label(title = \"x\")
        private String title;
        String alias;
        Pair(String value) {
            alias = title;
            title = value;
        }
    }
}
";
    let lines: Vec<u64> = uninit_findings(source, "annotation_elements")
        .into_iter()
        .map(|(line, ..)| line)
        .collect();
    assert_eq!(lines, vec![16]);
}
