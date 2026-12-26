//! Error Prone on source sets whose annotation processors only add files. `fixtures/errorprone-processors` is the
//! hand-written code, `errorprone-processors-generated` what AutoValue 1.11.0 and MapStruct 1.6.3 wrote for it and
//! `errorprone-processors-classes` the class files of the compile. `expected/errorprone-processors.json` holds what
//! Error Prone 2.50.0 reported on the hand-written code with those processors.
mod handed;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = (String, String, u64, u64);

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

fn java_files(root: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(root).expect("fixture folder").filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            java_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "java") {
            out.push(path);
        }
    }
}

/// The engine's rows over the written sources of `fixture` with `context` read as context, each counted.
fn rows_of(fixture: &str, context: Option<&str>, classes: &str) -> BTreeMap<Row, usize> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let source = fixtures().join(fixture);
    let mut files = Vec::new();
    java_files(&source, &mut files);
    if let Some(context) = context {
        java_files(&fixtures().join(context), &mut files);
    }
    files.sort();
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stem = std::env::temp_dir().join(format!("nitpicker-engine-{fixture}-{}-{run}", std::process::id()));
    let (list, out) = (stem.with_extension("txt"), stem.with_extension("json"));
    std::fs::write(
        &list,
        files
            .iter()
            .map(|file| format!("{}\n", file.display()))
            .collect::<String>(),
    )
    .expect("list");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg("--files")
        .arg(&list)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out);
    command.arg("--errorprone-audit-classes").arg(fixtures().join(classes));
    if let Some(context) = context {
        command.arg("--errorprone-context-roots").arg(fixtures().join(context));
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = (std::fs::remove_file(&out), std::fs::remove_file(&list));
    let prefix = format!("{}/", source.display());
    assert_eq!(
        handed::handed_back(&report, &prefix),
        Default::default(),
        "checks left to Error Prone"
    );
    let mut counts = BTreeMap::new();
    for finding in report["findings"].as_array().expect("findings") {
        let file = finding["file"].as_str().expect("file");
        let row = (
            file.strip_prefix(&prefix).unwrap_or(file).to_string(),
            finding["rule"].as_str().expect("rule").to_string(),
            finding["line"].as_u64().expect("line"),
            finding["column"].as_u64().expect("column"),
        );
        *counts.entry(row).or_default() += 1;
    }
    counts
}

fn without(rows: BTreeMap<Row, usize>, rules: &[&str]) -> BTreeMap<Row, usize> {
    rows.into_iter()
        .filter(|(row, _)| !rules.contains(&row.1.as_str()))
        .collect()
}

/// `Prices.java` compares a field that may be null: the engine's nullness dataflow answers it as Error Prone does.
#[test]
fn error_prone_checks_report_what_error_prone_reports_next_to_autovalue_and_mapstruct() {
    let found = without(
        rows_of(
            "errorprone-processors",
            Some("errorprone-processors-generated"),
            "errorprone-processors-classes",
        ),
        &["NullAway", "_MayReport"],
    );
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/errorprone-processors.json");
    let mut wanted = BTreeMap::new();
    for row in serde_json::from_str::<Vec<Row>>(&std::fs::read_to_string(file).expect("expected")).expect("rows") {
        *wanted.entry(row).or_default() += 1;
    }
    let wanted = without(wanted, &["NullAway"]);
    assert_eq!(found, wanted);
}

#[test]
fn classes_processors_only_added_files_to_match_their_class_files() {
    let rewritten: Vec<Row> = rows_of(
        "errorprone-processors",
        Some("errorprone-processors-generated"),
        "errorprone-processors-classes",
    )
    .into_keys()
    .filter(|row| row.1 == "_Rewritten" || row.0.starts_with('/'))
    .collect();
    assert_eq!(rewritten, Vec::<Row>::new());
}

/// Members, member classes and modifiers Lombok wrote are the class file's to say: `Audit`, `Badge`, `Pass`, `Roster`
/// and `Shift` hold only what Lombok added, `Helpers` and `Holder` what `@UtilityClass` made static.
#[test]
fn classes_lombok_wrote_members_and_modifiers_into_are_accounted_for_by_their_class_files() {
    let report = rows_of_messages("errorprone-lombok-members", "errorprone-lombok-members-classes");
    assert_eq!(report, Vec::<(String, u64, String)>::new());
}

/// `Entry` in a subclass of `LinkedHashMap` with no import of it is the inherited `java.util.Map.Entry`, not the
/// package-private `LinkedHashMap.Entry`, so `removeEldestEntry(Entry)` matches its class file. The class file was
/// built with `javac --release 17 -d errorprone-inherited-entry-classes ledger/Window.java`.
#[test]
fn an_inherited_member_type_named_without_an_import_matches_the_class_file() {
    let report = rows_of_messages("errorprone-inherited-entry", "errorprone-inherited-entry-classes");
    assert_eq!(report, Vec::<(String, u64, String)>::new());
}

/// The `_Rewritten` rows of the engine over a fixture: file, line and message, in order.
fn rows_of_messages(fixture: &str, classes: &str) -> Vec<(String, u64, String)> {
    let source = fixtures().join(fixture);
    let out = std::env::temp_dir().join(format!("nitpicker-engine-{fixture}-audit-{}.json", std::process::id()));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .arg("--errorprone-audit-classes")
        .arg(fixtures().join(classes));
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let mut rows: Vec<(String, u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "_Rewritten")
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (
                file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

/// `fixtures/errorprone-processors-shapes` is the source; its class files were compiled from
/// `errorprone-processors-shapes-rewritten`, which changes what a rewriting processor could change without touching
/// member names or counts. `Kept.java` compiles to what it says: javac's own members and repeated forms are no change,
/// and `Top$Alone.java` is a top-level class whose name only looks like one of `Top`'s. `Values.java` changes what
/// the first pass left alone: annotation values and counts, parameter and type-use annotations, `transient`, `throws`
/// and constants, with its `Same` class compiled unchanged; its stubs `ext.Flag` and `ext2.Flag` stand for an
/// annotation the index cannot resolve (`import ext.*`). The class files were built with
/// `javac -d out audit/Values.java ext/Flag.java ext2/Flag.java` in `-rewritten`, keeping `out/audit/Values*.class`.
#[test]
fn classes_whose_types_access_annotations_or_local_and_anonymous_classes_differ_from_their_class_files_are_named() {
    let report = rows_of_messages("errorprone-processors-shapes", "errorprone-processors-shapes-classes");
    let wanted = [
        ("audit/Extra.java", 3, "audit.Extra$1: no source"),
        ("audit/Nested.java", 5, "audit.Nested$Mode$1: method extra/0"),
        ("audit/Nested.java", 18, "audit.Nested$1Local: method thrice/1"),
        ("audit/Nested.java", 23, "audit.Nested$1: method added/0"),
        (
            "audit/Types.java",
            4,
            "audit.Types$Parameter: method take(Ljava/lang/Object;)V",
        ),
        (
            "audit/Types.java",
            8,
            "audit.Types$Returned: method name()Ljava/lang/Object;",
        ),
        ("audit/Types.java", 14, "audit.Types$FieldType: field count type long"),
        ("audit/Types.java", 18, "audit.Types$Visibility: method open()V access"),
        ("audit/Types.java", 22, "audit.Types$Final: method run()V access"),
        (
            "audit/Types.java",
            26,
            "audit.Types$Annotated: field label annotation java.lang.Deprecated",
        ),
        ("audit/Types.java", 30, "audit.Types$Arity: method <init>(II)V"),
        ("audit/Types.java", 34, "audit.Types$Sealed: class access"),
        (
            "audit/Types.java",
            36,
            "audit.Types$Listed: interfaces java.io.Serializable",
        ),
        (
            "audit/Types.java",
            38,
            "audit.Types$Spread: method all([Ljava/lang/String;)V access",
        ),
        (
            "audit/Types.java",
            42,
            "audit.Types$Dropped: method old()V annotation java.lang.Deprecated dropped",
        ),
        (
            "audit/Values.java",
            55,
            "audit.Values$Changed: field field annotation audit.Values$Mark value",
        ),
        (
            "audit/Values.java",
            60,
            "audit.Values$ChangedMethod: method run()V annotation audit.Values$Mark value",
        ),
        (
            "audit/Values.java",
            65,
            "audit.Values$Counted: method run()V annotation audit.Values$Dup count",
        ),
        (
            "audit/Values.java",
            71,
            "audit.Values$Lost: method run()V annotation audit.Values.Mark dropped",
        ),
        (
            "audit/Values.java",
            76,
            "audit.Values$Parameters: method take(Ljava/lang/String;)V parameter 0 annotation audit.Values$Mark value",
        ),
        (
            "audit/Values.java",
            80,
            "audit.Values$ParameterAdded: method take(Ljava/lang/String;)V parameter 0 annotation audit.Values.Mark",
        ),
        (
            "audit/Values.java",
            84,
            "audit.Values$ParameterLost: method take(Ljava/lang/String;)V parameter 0 annotation audit.Values.Mark dropped",
        ),
        (
            "audit/Values.java",
            88,
            "audit.Values$Typed: method name()Ljava/lang/String; annotation audit.Values.Use dropped",
        ),
        (
            "audit/Values.java",
            94,
            "audit.Values$TypedAdded: method name()Ljava/lang/String; type annotation audit.Values.Use",
        ),
        ("audit/Values.java", 100, "audit.Values$Cached: field cache transient"),
        ("audit/Values.java", 104, "audit.Values$Throwing: method run()V throws"),
        ("audit/Values.java", 108, "audit.Values$Text: field CS constant"),
        ("audit/Values.java", 112, "audit.Values$Number: field N constant"),
        (
            "audit/Values.java",
            116,
            "audit.Values$Named: method run()V annotation ext2.Flag",
        ),
    ];
    assert_eq!(
        report,
        wanted.map(|(file, line, message)| (file.to_string(), line, message.to_string()))
    );
}
