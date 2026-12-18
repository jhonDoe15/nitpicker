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
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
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
fn chained_assignments_write_fields_without_reading_them() {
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
    let mut unread: Vec<_> = findings
        .iter()
        .filter(|(rule, _, _)| rule == "URF_UNREAD_FIELD")
        .map(|(_, line, message)| (*line, message.as_str()))
        .collect();
    unread.sort_unstable();
    assert_eq!(
        unread,
        [
            (6, "Unread field: p.V.f"),
            (8, "Unread field: p.V.g"),
            (9, "Unread field: p.V.h"),
        ],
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

fn annotation(package: &str, name: &str) -> (String, String) {
    annotation_kept(package, name, "RUNTIME")
}

fn annotation_kept(package: &str, name: &str, retention: &str) -> (String, String) {
    let path = format!("{}/{name}.java", package.replace('.', "/"));
    let source = format!(
        "package {package};\n\n@java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.{retention})\npublic @interface {name} {{\n    String value() default \"\";\n}}\n"
    );
    (path, source)
}

/// The lines of the URF_UNREAD_FIELD findings of the engine on the files.
fn unread_lines(case: &str, files: &[(String, String)]) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-tail-unread-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (name, source) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, source).expect("write");
    }
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg(&dir).args(["--rules", "_SpotBugs", "--out"]).arg(&out).status().expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("URF_UNREAD_FIELD"))
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort_unstable();
    lines
}

/// An annotation javac drops (`@Retention(SOURCE)`) is not in the class file SpotBugs reads, so it does not make a
/// field read: `Generated` of `javax.annotation` (declared here), of `jakarta.annotation` (not on the class path) and
/// of the JDK. A kept annotation of the same package (`Nullable`) still does.
#[test]
fn annotations_javac_drops_do_not_make_a_field_read() {
    let files = vec![
        annotation_kept("javax.annotation", "Generated", "SOURCE"),
        annotation("javax.annotation", "Nullable"),
        (
            "p/Ledger.java".to_string(),
            "package p;

public class Ledger {
    @javax.annotation.Generated(\"tool\") private String stamped;
    @jakarta.annotation.Generated(\"tool\") private String marked;
    @javax.annotation.processing.Generated(\"tool\") private String written;
    @javax.annotation.Nullable private String optional;
    private String bare;

    void fill(String v) {
        stamped = v;
        marked = v;
        written = v;
        optional = v;
        bare = v;
    }
}
"
            .to_string(),
        ),
    ];
    assert_eq!(unread_lines("source-only", &files), vec![11, 12, 13, 15]);
}

/// SpotBugs takes a field as read by a framework when it carries Gson's `@SerializedName`, a JPA or Spring injection
/// annotation, or one whose simple name starts with `Inject`; the other annotations of the same libraries and a
/// look-alike `SerializedName` of another package do not count.
#[test]
fn fields_a_framework_reads_are_not_reported_as_unread() {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-tail-unread-framework-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut files = vec![
        annotation("com.google.gson.annotations", "SerializedName"),
        annotation("com.google.gson.annotations", "Expose"),
        annotation("javax.persistence", "Column"),
        annotation("org.springframework.beans.factory.annotation", "Value"),
        annotation("other", "Injected"),
        annotation("other", "SerializedName"),
    ];
    files.push((
        "p/Envelope.java".to_string(),
        "package p;

public class Envelope {
    @com.google.gson.annotations.SerializedName(\"n\") private String named;
    @com.google.gson.annotations.Expose private String exposed;
    @javax.persistence.Column private String column;
    @org.springframework.beans.factory.annotation.Value private String value;
    @other.Injected private String injected;
    @other.SerializedName private String lookalike;
    private String bare;

    public Envelope(String v) {
        named = v;
        exposed = v;
        column = v;
        value = v;
        injected = v;
        lookalike = v;
        bare = v;
    }
}
"
        .to_string(),
    ));
    for (name, source) in &files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, source).expect("write");
    }
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg(&dir).args(["--rules", "_SpotBugs", "--out"]).arg(&out).status().expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("URF_UNREAD_FIELD"))
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, vec![14, 18, 19]);
}
