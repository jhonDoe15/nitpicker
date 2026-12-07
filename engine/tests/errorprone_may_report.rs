//! The preconditions that decide which files a Java run still hands to Error Prone for checks the engine lacks.
use std::path::Path;
use std::process::Command;

fn may_report(case: &str, files: &[(&str, String)], checks: &str) -> Vec<(String, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-may-report-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("source");
    }
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .env("NP_EP_MAY_REPORT", checks)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut rows: Vec<(String, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "_MayReport")
        .map(|finding| {
            let file = Path::new(finding["file"].as_str().expect("file")).file_name().expect("name").to_string_lossy().into_owned();
            (file, finding["message"].as_str().expect("message").to_string())
        })
        .collect();
    rows.sort();
    rows
}

fn row(file: &str, checks: &str) -> (String, String) {
    (file.to_string(), checks.to_string())
}

#[test]
fn inline_me_inliner_needs_a_name_of_an_inline_me_member() {
    let api = "package p;\n@interface InlineMe { String replacement(); }\npublic class Api {\n  @InlineMe(replacement = \"this.fresh()\")\n  public void stale() {}\n  public void fresh() {}\n  @InlineMe(replacement = \"new Api()\")\n  public Api(int x) {}\n  public Api() {}\n}\n";
    let files = [
        ("Api.java", api.to_string()),
        ("Calls.java", "package p;\nclass Calls { void f(Api api) { api.stale(); } }\n".to_string()),
        ("Builds.java", "package p;\nclass Builds { Object f() { return new Api(1); } }\n".to_string()),
        ("Extends.java", "package p;\nclass Extends extends Api { Extends() { super(1); } }\n".to_string()),
        ("Escaped.java", "package p;\nclass Escaped { void f(Api api) { api.\\u0073tale(); } }\n".to_string()),
        ("Other.java", "package p;\nclass Other { void f(StringBuilder b) { b.reverse(); } }\n".to_string()),
    ];
    assert_eq!(
        may_report("members", &files, "InlineMeInliner"),
        vec![
            row("Api.java", "InlineMeInliner"),
            row("Builds.java", "InlineMeInliner"),
            row("Calls.java", "InlineMeInliner"),
            row("Escaped.java", "InlineMeInliner"),
            row("Extends.java", "InlineMeInliner"),
            row("Other.java", ""),
        ]
    );
}

#[test]
fn inline_me_inliner_cannot_report_without_inline_me_members() {
    let files = [("Calls.java", "package p;\nclass Calls { void f(StringBuilder b) { b.reverse(); } }\n".to_string())];
    assert_eq!(may_report("none", &files, "InlineMeInliner"), vec![row("Calls.java", "")]);
}

#[test]
fn equals_broken_for_null_needs_a_one_parameter_equals_declaration() {
    let files = [
        ("Call.java", "package p;\nclass Call { boolean f(Object a, Object b) { return a.equals(b); } }\n".to_string()),
        ("Override.java", "package p;\nclass Override { @Override public boolean equals(Object o) { return o.hashCode() == 1; } }\n".to_string()),
        ("Overload.java", "package p;\nclass Overload { boolean equals(Overload o) { return true; } }\n".to_string()),
        ("TwoParameters.java", "package p;\nclass TwoParameters { boolean equals(Object a, Object b) { return a == b; } }\n".to_string()),
        ("NoParameters.java", "package p;\nclass NoParameters { boolean equals() { return true; } }\n".to_string()),
        ("Varargs.java", "package p;\nclass Varargs { boolean equals(Object... o) { return true; } }\n".to_string()),
        ("Receiver.java", "package p;\nclass Receiver { boolean equals(Receiver this) { return true; } }\n".to_string()),
        ("Anonymous.java", "package p;\nclass Anonymous { Object f() { return new Object() { public boolean equals(Object o) { return true; } }; } }\n".to_string()),
        ("Local.java", "package p;\nclass Local { void f() { class In { public boolean equals(Object o) { return true; } } } }\n".to_string()),
        ("Nested.java", "package p;\nclass Nested { static class In { public boolean equals(Object o) { return true; } } }\n".to_string()),
        ("Rec.java", "package p;\nrecord Rec(int a) { public boolean equals(Object o) { return o == this; } }\n".to_string()),
        ("Kind.java", "package p;\nenum Kind { A; public boolean equals(Object o) { return true; } }\n".to_string()),
        ("Interface.java", "package p;\ninterface Interface { boolean equals(Object o); }\n".to_string()),
        ("Escaped.java", "package p;\nclass Escaped { public boolean \\u0065quals(Object o) { return true; } }\n".to_string()),
        ("Other.java", "package p;\nclass Other { boolean same(Object o) { return true; } }\n".to_string()),
    ];
    let found = |file: &str| row(file, "EqualsBrokenForNull");
    assert_eq!(
        may_report("equals", &files, "EqualsBrokenForNull"),
        vec![
            found("Anonymous.java"),
            row("Call.java", ""),
            found("Escaped.java"),
            found("Interface.java"),
            found("Kind.java"),
            found("Local.java"),
            found("Nested.java"),
            row("NoParameters.java", ""),
            row("Other.java", ""),
            found("Overload.java"),
            found("Override.java"),
            found("Rec.java"),
            row("Receiver.java", ""),
            row("TwoParameters.java", ""),
            found("Varargs.java"),
        ]
    );
}
