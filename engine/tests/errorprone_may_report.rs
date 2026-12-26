//! The files the engine hands back for `RedundantNullCheck`, a check it runs.
mod handed;
use std::path::Path;
use std::process::Command;

fn redundant_null_fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// Compiles every source under `library` into a fresh class folder, the way a project's class path holds it.
fn compiled_library(case: &str, library: &Path) -> std::path::PathBuf {
    let classes = std::env::temp_dir().join(format!("nitpicker-engine-library-{}-{case}", std::process::id()));
    let mut sources = Vec::new();
    let mut pending = vec![library.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).expect("library").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                sources.push(path);
            }
        }
    }
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    assert!(
        Command::new(javac)
            .arg("-d")
            .arg(&classes)
            .args(&sources)
            .env_remove("JAVA_TOOL_OPTIONS")
            .status()
            .expect("javac runs")
            .success()
    );
    classes
}

/// Compiles the library of the RedundantNullCheck fixture, then removes the annotation class `lib2.Gone` uses: javac
/// keeps its name in the class file.
fn redundant_null_classes(case: &str) -> std::path::PathBuf {
    let classes = compiled_library(
        case,
        &redundant_null_fixture("errorprone-redundant-null").join("library"),
    );
    std::fs::remove_file(classes.join("lib2").join("gone").join("NonNull.class")).expect("annotation class");
    classes
}

/// The `RedundantNullCheck` rows (`file`, `line`, `column`) and the files handed back to Error Prone for it, relative
/// to `source`.
fn redundant_null_run(source: &Path, classes: &Path, lombok: bool) -> (Vec<(String, u64, u64)>, Vec<String>) {
    // One report file per class folder: the tests run in parallel in one process.
    let out = classes.with_extension("json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg(source)
        .args(["--rules", "_ErrorProne", "--classpath"])
        .arg(classes);
    if lombok {
        command.arg("--lombok");
    }
    assert!(command.arg("--out").arg(&out).status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let relative = |finding: &serde_json::Value| {
        finding["file"]
            .as_str()
            .expect("file")
            .strip_prefix(&prefix)
            .expect("under the source folder")
            .to_string()
    };
    let findings = report["findings"].as_array().expect("findings");
    let mut rows: Vec<(String, u64, u64)> = findings
        .iter()
        .filter(|finding| finding["rule"] == "RedundantNullCheck")
        .map(|finding| {
            (
                relative(finding),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
            )
        })
        .collect();
    rows.sort();
    let handed = handed::handed_back(&report, &prefix)
        .into_iter()
        .filter(|(_, check)| check == "RedundantNullCheck")
        .map(|(file, _)| file)
        .collect();
    (rows, handed)
}

/// The rows Error Prone 2.50.0 reported (`file`, `line`, `column`).
fn redundant_null_expected(name: &str) -> Vec<(String, u64, u64)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join(name);
    let rows: Vec<(String, String, u64, u64)> =
        serde_json::from_str(&std::fs::read_to_string(path).expect("expected")).expect("rows");
    rows.into_iter()
        .map(|(file, _, line, column)| (file, line, column))
        .collect()
}

/// Files the engine hands back to Error Prone, each for a case it does not model.
const HANDED: &[(&str, &str)] = &[("app/UnicodeEscape.java", "a unicode escape can spell any name")];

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
    assert!(
        rows.iter().all(|row| !handed.contains(&row.0)),
        "reported and handed back: {rows:?}"
    );
}

/// Annotations on arrays, varargs and qualified types, by `@Target`; record components read as field, accessor and
/// compact constructor parameter; pattern bindings; names of an enclosing method; overloads; and members of other
/// source files, in null-marked and plain packages: the engine answers each one as Error Prone 2.50.0 does, and hands
/// back the few shapes it does not prove.
#[test]
fn redundant_null_check_answers_declarations_beyond_plain_members() {
    let classes = redundant_null_classes("places");
    let source = redundant_null_fixture("errorprone-redundant-null").join("places");
    let (rows, handed) = redundant_null_run(&source, &classes, false);
    let _ = std::fs::remove_dir_all(&classes);
    // A pattern binding read through a class body, a `for` initializer next to a binding, a local interface's field.
    assert_eq!(
        handed,
        [
            "p/Z1.java",
            "p/Z2.java",
            "p/Z6.java",
            "q/Z22.java",
            "q/Z23.java",
            "q/Z27.java"
        ]
    );
    let expected: Vec<(String, u64, u64)> = redundant_null_expected("errorprone-redundant-null-places.json")
        .into_iter()
        .filter(|row| !handed.contains(&row.0))
        .collect();
    assert_eq!(rows, expected);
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
    assert!(
        rows.iter()
            .all(|row| !option_rows.iter().any(|(file, ..)| *file == row.0)),
        "{rows:?}"
    );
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

/// A unicode escape inside a string, text block, character literal or comment that cannot end it changes no token, so
/// the engine answers those files as Error Prone 2.50.0 does; an escape that ends a literal or spells an operator still
/// sends the file back.
#[test]
fn redundant_null_check_answers_files_whose_unicode_escapes_change_no_token() {
    let classes = redundant_null_classes("escapes");
    let source = redundant_null_fixture("errorprone-redundant-null").join("escapes");
    let (rows, handed) = redundant_null_run(&source.join("p"), &classes, false);
    let _ = std::fs::remove_dir_all(&classes);
    assert_eq!(handed, ["EscapedOperator.java", "EscapedQuote.java"]);
    let expected: Vec<(String, u64, u64)> = redundant_null_expected("errorprone-redundant-null-escapes.json")
        .into_iter()
        .map(|(file, line, column)| (file.trim_start_matches("p/").to_string(), line, column))
        .filter(|row| !handed.contains(&row.0))
        .collect();
    assert_eq!(rows, expected);
}

/// A member of another source file is answered from that file when its escapes change no token, and the check that
/// reads it goes back to Error Prone when they do.
#[test]
fn redundant_null_check_answers_members_of_files_whose_unicode_escapes_change_no_token() {
    let classes = redundant_null_classes("escapes-elsewhere");
    let source = redundant_null_fixture("errorprone-redundant-null")
        .join("escapes")
        .join("q");
    let (rows, handed) = redundant_null_run(&source, &classes, false);
    let _ = std::fs::remove_dir_all(&classes);
    assert_eq!(handed, ["Quoted.java", "UsesQuoted.java"]);
    let expected: Vec<(String, u64, u64)> = redundant_null_expected("errorprone-redundant-null-escapes-elsewhere.json")
        .into_iter()
        .map(|(file, line, column)| (file.trim_start_matches("q/").to_string(), line, column))
        .filter(|row| !handed.contains(&row.0))
        .collect();
    assert_eq!(rows, expected);
}
