//! The preconditions that decide which files a Java run still hands to Error Prone for checks the engine lacks, and the
//! files the engine hands back for `RedundantNullCheck`, a check it runs.
use std::path::Path;
use std::process::Command;

fn may_report(case: &str, files: &[(&str, String)], checks: &str) -> Vec<(String, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-may-report-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("source");
    }
    let rows = may_report_in(&dir, None, checks);
    let _ = std::fs::remove_dir_all(&dir);
    rows
}

/// The `_MayReport` rows (file relative to `dir`, checks) of a run over a folder of sources, with an optional class path.
fn may_report_in(dir: &Path, classes: Option<&Path>, checks: &str) -> Vec<(String, String)> {
    // A report file of its own: the tests run in parallel in one process.
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let out = std::env::temp_dir().join(format!("nitpicker-engine-may-report-{}-{}.json", std::process::id(), RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg(dir).args(["--rules", "_ErrorProne", "--out"]).arg(&out).env("NP_EP_MAY_REPORT", checks);
    if let Some(classes) = classes {
        command.arg("--classpath").arg(classes);
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", dir.display());
    let mut rows: Vec<(String, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "_MayReport")
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (file.strip_prefix(&prefix).unwrap_or(file).to_string(), finding["message"].as_str().expect("message").to_string())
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

/// Compiles every source under `library` into a fresh class folder, the way a project's class path holds it.
fn compiled_library(case: &str, library: &Path) -> std::path::PathBuf {
    let classes = std::env::temp_dir().join(format!("nitpicker-engine-library-{}-{case}", std::process::id()));
    let mut sources = Vec::new();
    let mut pending = vec![library.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).expect("library").flatten() {
            let path = entry.path();
            if path.is_dir() { pending.push(path) } else { sources.push(path) }
        }
    }
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME")).join("bin").join("javac");
    assert!(Command::new(javac).arg("-d").arg(&classes).args(&sources).env_remove("JAVA_TOOL_OPTIONS").status().expect("javac runs").success());
    classes
}

/// Compiles the library of the RedundantNullCheck fixture, then removes the annotation class `lib2.Gone` uses: javac
/// keeps its name in the class file.
fn redundant_null_classes(case: &str) -> std::path::PathBuf {
    let classes = compiled_library(case, &redundant_null_fixture("errorprone-redundant-null").join("library"));
    std::fs::remove_file(classes.join("lib2").join("gone").join("NonNull.class")).expect("annotation class");
    classes
}

/// The `RedundantNullCheck` rows (`file`, `line`, `column`) and the files handed back to Error Prone for it, relative
/// to `source`.
fn redundant_null_run(source: &Path, classes: &Path, lombok: bool) -> (Vec<(String, u64, u64)>, Vec<String>) {
    // One report file per class folder: the tests run in parallel in one process.
    let out = classes.with_extension("json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg(source).args(["--rules", "_ErrorProne", "--classpath"]).arg(classes);
    if lombok {
        command.arg("--lombok");
    }
    assert!(command.arg("--out").arg(&out).status().expect("engine runs").success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let relative = |finding: &serde_json::Value| finding["file"].as_str().expect("file").strip_prefix(&prefix).expect("under the source folder").to_string();
    let findings = report["findings"].as_array().expect("findings");
    let mut rows: Vec<(String, u64, u64)> = findings
        .iter()
        .filter(|finding| finding["rule"] == "RedundantNullCheck")
        .map(|finding| (relative(finding), finding["line"].as_u64().expect("line"), finding["column"].as_u64().expect("column")))
        .collect();
    rows.sort();
    let mut handed: Vec<String> = findings
        .iter()
        .filter(|finding| finding["rule"] == "_HandBack" && finding["message"].as_str().is_some_and(|checks| checks.split(',').any(|check| check == "RedundantNullCheck")))
        .map(relative)
        .collect();
    handed.sort();
    (rows, handed)
}

/// The rows Error Prone 2.50.0 reported (`file`, `line`, `column`).
fn redundant_null_expected(name: &str) -> Vec<(String, u64, u64)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("expected").join(name);
    let rows: Vec<(String, String, u64, u64)> = serde_json::from_str(&std::fs::read_to_string(path).expect("expected")).expect("rows");
    rows.into_iter().map(|(file, _, line, column)| (file, line, column)).collect()
}

/// Files the engine hands back to Error Prone, each for a case it does not model.
const HANDED: &[(&str, &str)] = &[
    ("app/Binding.java", "a pattern binding: its flow scope is not worked out"),
    ("app/OtherNullMarkedClass.java", "a `NullMarked` that is not JSpecify's: Error Prone does not read it"),
    ("app/OtherSourceFileDeclNonNullMethod.java", "the method is declared in another source file"),
    ("app/OtherSourceFileMethod.java", "the method is declared in another source file"),
    ("app/RecordCompact.java", "a name in a compact constructor that is no local is a record component"),
    ("app/RecordCompactNonNull.java", "a name in a compact constructor that is no local is a record component"),
    ("app/UnicodeEscape.java", "a unicode escape can spell any name"),
    ("appm/Binding.java", "a pattern binding: its flow scope is not worked out"),
    ("appm/NullableOnArrayParam.java", "a nullable annotation inside an array type"),
    ("appm/ParameterOfOuterMethodInAnonymousClass.java", "a name of an enclosing method, read inside a class body"),
    ("appm/TwoOverloads.java", "two overloads of one arity that the resolver does not tell apart, and that disagree on nullness"),
];

#[test]
fn redundant_null_check_reports_what_error_prone_reports_and_hands_back_what_it_does_not_model() {
    let classes = redundant_null_classes("sources");
    let source = redundant_null_fixture("errorprone-redundant-null").join("sources");
    let (rows, handed) = redundant_null_run(&source, &classes, false);
    let _ = std::fs::remove_dir_all(&classes);
    let expected = redundant_null_expected("errorprone-redundant-null.json");
    let handed_files: Vec<String> = HANDED.iter().map(|(file, _)| file.to_string()).collect();
    assert_eq!(handed, handed_files);
    let reported_elsewhere: Vec<&(String, u64, u64)> = expected.iter().filter(|row| !handed.contains(&row.0)).collect();
    let mut kept: Vec<&(String, u64, u64)> = rows.iter().collect();
    kept.sort();
    assert_eq!(kept, reported_elsewhere);
    assert!(rows.iter().all(|row| !handed.contains(&row.0)), "reported and handed back: {rows:?}");
}

/// A call to `Objects.requireNonNull` is flagged only with the check's `CheckRequireNonNull` option, which sends the
/// check to Error Prone, so the engine says nothing about it.
#[test]
fn redundant_null_check_leaves_require_non_null_to_the_option() {
    let classes = redundant_null_classes("require");
    let source = redundant_null_fixture("errorprone-redundant-null").join("sources");
    let (rows, _) = redundant_null_run(&source, &classes, false);
    let _ = std::fs::remove_dir_all(&classes);
    let option_rows = redundant_null_expected("errorprone-redundant-null-require-non-null.json");
    assert!(!option_rows.is_empty());
    assert!(rows.iter().all(|row| !option_rows.iter().any(|(file, ..)| *file == row.0)), "{rows:?}");
}

#[test]
fn redundant_null_check_leaves_the_null_checks_lombok_writes_alone() {
    let classes = redundant_null_classes("lombok");
    let source = redundant_null_fixture("errorprone-redundant-null-lombok");
    let (rows, handed) = redundant_null_run(&source, &classes, true);
    let _ = std::fs::remove_dir_all(&classes);
    assert!(rows.is_empty(), "{rows:?}");
    // Lombok writes the null check of a `@NonNull` parameter at the annotation: generated code, whose findings the engine
    // never reports (the README, "Error Prone on code Lombok rewrote").
    assert!(handed.is_empty(), "{handed:?}");
}

fn wildcard_fixture(folder: &str) -> std::path::PathBuf {
    redundant_null_fixture("errorprone-unsafe-wildcard").join(folder)
}

/// The Java files under a folder, relative to it.
fn java_files(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(next).expect("folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path.strip_prefix(folder).expect("under the folder").display().to_string());
            }
        }
    }
    found.sort();
    found
}

/// The files of a folder with the check's gate on and off, from a run of the engine.
fn wildcard_gate(folder: &str, classes: Option<&Path>) -> (Vec<String>, Vec<String>) {
    let source = wildcard_fixture(folder);
    let rows = may_report_in(&source, classes, "UnsafeWildcard");
    let held = rows.iter().filter(|(_, checks)| checks == "UnsafeWildcard").map(|(file, _)| file.clone()).collect();
    let off = rows.iter().filter(|(_, checks)| checks.is_empty()).map(|(file, _)| file.clone()).collect();
    (held, off)
}

#[test]
fn unsafe_wildcard_holds_in_every_file_when_a_source_site_can_report() {
    let (held, off) = wildcard_gate("unsafe", None);
    assert_eq!(held, java_files(&wildcard_fixture("unsafe")));
    assert_eq!(held.len(), 42);
    assert!(off.is_empty());
    let expected = redundant_null_expected("errorprone-unsafe-wildcard.json");
    assert!(expected.iter().filter(|(file, ..)| file.starts_with("unsafe/")).all(|(file, ..)| held.contains(&file["unsafe/".len()..].to_string())));
}

#[test]
fn unsafe_wildcard_is_off_when_every_site_keeps_its_bound() {
    let (held, off) = wildcard_gate("safe", None);
    assert!(held.is_empty(), "{held:?}");
    assert_eq!(off, java_files(&wildcard_fixture("safe")));
    assert_eq!(off.len(), 6);
    assert!(redundant_null_expected("errorprone-unsafe-wildcard.json").iter().all(|(file, ..)| !file.starts_with("safe/")));
}

/// A class path site that keeps its bound, one that names a class the path lacks (javac gives up there), and one a
/// file that never writes `super` reaches.
#[test]
fn unsafe_wildcard_reads_the_class_path() {
    let library = compiled_library("wildcards-safe", &wildcard_fixture("library"));
    std::fs::remove_file(library.join("lib").join("Gone.class")).expect("class file");
    let (held, off) = wildcard_gate("uses-library", Some(&library));
    let _ = std::fs::remove_dir_all(&library);
    assert!(held.is_empty(), "{held:?}");
    assert_eq!(off.len(), 3);
    let library = compiled_library("wildcards-unsafe", &wildcard_fixture("library-unsafe"));
    let (held, off) = wildcard_gate("uses-library-unsafe", Some(&library));
    let _ = std::fs::remove_dir_all(&library);
    assert_eq!(held, vec!["Plain.java".to_string(), "UsesLibrary.java".to_string()].iter().map(|name| format!("u/{name}")).collect::<Vec<_>>());
    assert!(off.is_empty());
}

/// The project is built from outlines that blank method bodies; a body that writes a `? super` argument or a unicode
/// escape stays, so its sites are read.
#[test]
fn unsafe_wildcard_reads_method_bodies_that_write_a_site() {
    let box_class = ("Box.java", "package p;\npublic class Box<T extends Number> {}\n".to_string());
    let held = [("Holder.java", "package p;\nclass Holder<U> { void m() { Box<? super U> b = null; } }\n".to_string()), box_class.clone()];
    assert_eq!(may_report("body-site", &held, "UnsafeWildcard"), vec![row("Box.java", "UnsafeWildcard"), row("Holder.java", "UnsafeWildcard")]);
    let escaped = [("Escaped.java", "package p;\nclass Escaped { void m() { Object o = \"\\u0041\"; } }\n".to_string())];
    assert_eq!(may_report("body-escape", &escaped, "UnsafeWildcard"), vec![row("Escaped.java", "UnsafeWildcard")]);
    let kept = [("Kept.java", "package p;\nclass Kept<T> { void m() { java.util.Comparator<? super T> c = null; } }\n".to_string()), box_class];
    assert_eq!(may_report("body-safe", &kept, "UnsafeWildcard"), vec![row("Box.java", ""), row("Kept.java", "")]);
}
