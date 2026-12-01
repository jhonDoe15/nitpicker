//! Regression tests for URF_UNREAD_FIELD with self-assignments and double assignments (issue #2771).
use std::process::Command;

fn run_spotbugs(name: &str, java_source: &str) -> Vec<(String, u64, String)> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-tail-unread-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let pkg = dir.join("p");
    std::fs::create_dir_all(&pkg).expect("create temp dir");
    std::fs::write(pkg.join("V.java"), java_source).expect("write java");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-tail-unread-{name}-{}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            (
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect()
}

#[test]
fn self_assignment_only_fields_are_not_reported_as_unread() {
    let findings = run_spotbugs(
        "self_only",
        r#"package p;
public class V {
    int f; int count; double d; long l;
    void a(int x) { this.f = this.f; }
    void b() { this.count = this.count; }
    void c() { d = d; }
    void e() { l = l; }
}
"#,
    );
    let unread: Vec<_> = findings
        .iter()
        .filter(|(rule, _, _)| rule.starts_with("URF_UNREAD"))
        .collect();
    assert!(
        unread.is_empty(),
        "expected no URF_UNREAD_* findings, got {unread:?}"
    );
    let self_assigns: Vec<_> = findings
        .iter()
        .filter(|(rule, _, _)| rule == "SA_FIELD_SELF_ASSIGNMENT")
        .collect();
    assert_eq!(
        self_assigns.len(),
        4,
        "expected 4 SA_FIELD_SELF_ASSIGNMENT findings, got {self_assigns:?}"
    );
}

#[test]
fn double_assigned_fields_are_not_reported_as_unread() {
    let findings = run_spotbugs(
        "double_assign",
        r#"package p;
public class V {
    int f;
    int g;
    int h;
    void a() { f = 1; }
    void b() { f = f = 3; }
    void c() { this.g = this.g = 4; }
    void d() { h = (h = 5); }
}
"#,
    );
    let unread: Vec<_> = findings
        .iter()
        .filter(|(rule, _, _)| rule.starts_with("URF_UNREAD"))
        .collect();
    assert!(
        unread.is_empty(),
        "expected no URF_UNREAD_* findings, got {unread:?}"
    );
}

#[test]
fn truly_unread_fields_and_mixed_store_plus_self_assign_still_report() {
    let findings = run_spotbugs(
        "truly_unread",
        r#"package p;
public class V {
    private int a;
    public int b;
    private int c;
    private int d;
    private int e;
    void set() {
        a = 1;
        b = 2;
        c = d = 3;
        e = 4;
    }
    void self() {
        this.e = this.e;
    }
}
"#,
    );
    let mut unread: Vec<_> = findings
        .into_iter()
        .filter(|(rule, _, _)| rule.starts_with("URF_UNREAD"))
        .map(|(rule, _, message)| (rule, message))
        .collect();
    unread.sort();
    assert_eq!(
        unread,
        vec![
            (
                "URF_UNREAD_FIELD".to_string(),
                "Unread field: p.V.a".to_string()
            ),
            (
                "URF_UNREAD_FIELD".to_string(),
                "Unread field: p.V.c".to_string()
            ),
            (
                "URF_UNREAD_FIELD".to_string(),
                "Unread field: p.V.d".to_string()
            ),
            (
                "URF_UNREAD_FIELD".to_string(),
                "Unread field: p.V.e".to_string()
            ),
            (
                "URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD".to_string(),
                "Unread public/protected field: p.V.b".to_string()
            ),
        ]
    );
}

#[test]
fn unused_and_unwritten_fields_report_and_framework_fields_do_not() {
    let findings = run_spotbugs(
        "unused_unwritten",
        r#"package p;
public class V {
    private int unused;
    public int openUnused;
    private String unwritten;
    private int both;
    @Inject private String injected;
    String read() { return unwritten + both; }
    void set() { both = 1; }
}
@interface Inject {}
"#,
    );
    let mut got: Vec<_> = findings
        .into_iter()
        .filter(|(rule, _, _)| rule.starts_with("UUF_") || rule.starts_with("UWF_"))
        .map(|(rule, _, message)| (rule, message))
        .collect();
    got.sort();
    assert_eq!(
        got,
        vec![
            ("UUF_UNUSED_FIELD".to_string(), "Unused field: p.V.unused".to_string()),
            (
                "UUF_UNUSED_PUBLIC_OR_PROTECTED_FIELD".to_string(),
                "Unused public or protected field: p.V.openUnused".to_string()
            ),
            ("UWF_UNWRITTEN_FIELD".to_string(), "Unwritten field: p.V.unwritten".to_string()),
        ]
    );
}
