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

fn redundant_null_fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

/// Compiles the library of the RedundantNullCheck fixture into a fresh folder, the way a project's class path holds it,
/// then removes the annotation class `lib2.Gone` uses: javac keeps its name in the class file.
fn redundant_null_classes(case: &str) -> std::path::PathBuf {
    let classes = std::env::temp_dir().join(format!("nitpicker-engine-redundant-null-{}-{case}", std::process::id()));
    let mut sources = Vec::new();
    let mut pending = vec![redundant_null_fixture("errorprone-redundant-null").join("library")];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).expect("library").flatten() {
            let path = entry.path();
            if path.is_dir() { pending.push(path) } else { sources.push(path) }
        }
    }
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME")).join("bin").join("javac");
    assert!(Command::new(javac).arg("-d").arg(&classes).args(&sources).env_remove("JAVA_TOOL_OPTIONS").status().expect("javac runs").success());
    std::fs::remove_file(classes.join("lib2").join("gone").join("NonNull.class")).expect("annotation class");
    classes
}

/// The files, relative to `source`, in which the precondition of RedundantNullCheck holds.
fn redundant_null_held(source: &Path, classes: &Path, lombok: bool) -> Vec<String> {
    let out = std::env::temp_dir().join(format!("nitpicker-engine-redundant-null-{}-{}.json", std::process::id(), lombok));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg(source).args(["--rules", "_ErrorProne", "--classpath"]).arg(classes);
    if lombok {
        command.arg("--lombok");
    }
    assert!(command.arg("--out").arg(&out).env("NP_EP_MAY_REPORT", "RedundantNullCheck").status().expect("engine runs").success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let mut held: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "_MayReport" && finding["message"] == "RedundantNullCheck")
        .map(|finding| finding["file"].as_str().expect("file").strip_prefix(&prefix).expect("under the source folder").to_string())
        .collect();
    held.sort();
    held
}

fn redundant_null_expected(name: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("expected").join(name);
    let rows: Vec<(String, String, u64, u64)> = serde_json::from_str(&std::fs::read_to_string(path).expect("expected")).expect("rows");
    rows.into_iter().map(|(file, ..)| file).collect()
}

/// Files where the precondition holds and Error Prone reports nothing, each for a reason the gate does not model.
const HELD_WITHOUT_A_ROW: &[(&str, &str)] = &[
    ("app/OtherSourceFileMethod.java", "the method is declared in another source file, which this gate leaves to the cross-file ticket"),
    ("app/RecordCompact.java", "a name in a compact constructor that is no local is a record component, whose annotations propagate in ways the gate does not model"),
    ("appm/NullableOnArrayParam.java", "a nullable annotation on the array type (`String @Nullable []`) is not read from the declaration"),
];

#[test]
fn redundant_null_check_holds_wherever_error_prone_reports() {
    let classes = redundant_null_classes("sources");
    let source = redundant_null_fixture("errorprone-redundant-null").join("sources");
    let held = redundant_null_held(&source, &classes, false);
    let _ = std::fs::remove_dir_all(&classes);
    let mut expected: Vec<String> = [
        redundant_null_expected("errorprone-redundant-null.json"),
        redundant_null_expected("errorprone-redundant-null-require-non-null.json"),
        HELD_WITHOUT_A_ROW.iter().map(|(file, _)| file.to_string()).collect(),
    ]
    .concat();
    expected.sort();
    assert_eq!(held, expected);
}

#[test]
fn redundant_null_check_follows_lombok_null_checks() {
    let classes = redundant_null_classes("lombok");
    let source = redundant_null_fixture("errorprone-redundant-null-lombok");
    let held = redundant_null_held(&source, &classes, true);
    let _ = std::fs::remove_dir_all(&classes);
    assert_eq!(held, vec!["app/LombokNonNull.java".to_string(), "app/LombokParam.java".to_string()]);
}
