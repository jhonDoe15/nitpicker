//! Error Prone on code Lombok rewrote. `expected/errorprone-lombok.json` holds what Error Prone 2.50.0 with
//! Lombok 1.18.46 reported on the written code of `fixtures/errorprone-lombok`, and
//! `expected/errorprone-lombok-generated.json` what it reported inside the code Lombok generated: the known
//! differences, which the engine never reports. Both come from `parity/errorprone/lombok/corpus.py expected`.
//! `fixtures/errorprone-lombok-members` comes with the class files javac and Lombok wrote for it
//! (`errorprone-lombok-members-classes`): the engine reads the members Lombok added from them.
//! `fixtures/errorprone-lombok-modelled` (with `errorprone-lombok-modelled-classes`) uses the rewrites the engine
//! models: doc comments Lombok strips on fields it writes accessors from (none reported when a field-level accessor
//! annotation that wrote its accessor comes first, as Lombok removes it: `Single.code`, not `Single.label` or the
//! `@Getter(AccessLevel.NONE)` of `Single.Hidden`), the null checks of `@NonNull` parameters,
//! the initializers `@Builder.Default` moves, and the code `@SneakyThrows`, `@Cleanup`, `@Synchronized` and `@Locked`
//! wrap around written statements (`shop/wrapping`, with a `javax.annotation.concurrent.GuardedBy` source).
//! `expected/errorprone-lombok-modelled.json` holds the rows of Error Prone 2.50.0 with Lombok 1.18.46 there, for the
//! checks the engine ports, without findings inside or sharing a position with generated code. `Locals` declares `val` locals with modifiers and annotations; the folders below `shop`
//! configure the other kinds of `@NonNull` check, with varargs and record components; the files that still have a
//! `_LombokRewrite` row (a type-use `@NonNull`, a record writing its canonical constructor, a written
//! `com.google.common.base.Preconditions`) go to Error Prone and are not compared.
//! `fixtures/errorprone-lombok-nullaway` (with `errorprone-lombok-nullaway-classes`) runs NullAway on classes whose
//! accessors, builders and constructors Lombok wrote: `expected/errorprone-lombok-nullaway.json` holds the rows of
//! Error Prone 2.50.0 and NullAway 0.14.2 with Lombok 1.18.46 (`StringConcatToTextBlock` crashes on Lombok's
//! `@NonNull` checks and was switched off, as Java runs do), without findings sharing a position with generated code.
//! NullAway's findings at a constructor Lombok wrote stay, as in Java runs: they sit on the annotation that asked for it.
//! `fixtures/errorprone-lombok-builders` (with `errorprone-lombok-builders-classes`) customizes builder classes
//! Lombok fills in: a written class extending a `@SuperBuilder` builder Lombok wrote, and written builder classes
//! Lombok adds fields to. `expected/errorprone-lombok-builders.json` holds Error Prone 2.50.0's and NullAway 0.14.2's
//! rows with Lombok 1.18.46, without NullAway in the two files that hand it back to Error Prone.
//! `fixtures/errorprone-lombok-rewrites` uses each Lombok feature that rewrites written code in a way the engine does
//! not model: the engine lists those places as `_LombokRewrite` rows, so a run leaves the file to Error Prone.
//! `fixtures/errorprone-lombok-crashes` holds the code Lombok writes that Error Prone 2.50.0 crashes on with Lombok
//! 1.18.46 (checked one file at a time): `_Crash` rows name the check per file, so a run leaves it to Error Prone.
//! The other tests leave `_Crash` rows out. The expected rows leave out the places where the engine departs from Error
//! Prone on purpose (docs/java-preset/error-prone-and-nullaway.md, "Known differences from Error Prone"):
//! `CheckReturnValue` on the setters Lombok writes into a builder (#4275).
mod handed;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, u64);

fn counted(rows: impl IntoIterator<Item = Row>) -> BTreeMap<Row, usize> {
    let mut counts = BTreeMap::new();
    for row in rows {
        *counts.entry(row).or_default() += 1;
    }
    counts
}

fn expected(name: &str) -> BTreeMap<Row, usize> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join(format!("{name}.json"));
    counted(serde_json::from_str::<Vec<Row>>(&std::fs::read_to_string(file).expect("expected")).expect("rows"))
}

const LOMBOK_REWRITE: &str = "_LombokRewrite";
const CRASH: &str = "_Crash";

fn engine_rows() -> BTreeMap<Row, usize> {
    rows_of("errorprone-lombok", false)
        .into_iter()
        .filter(|(row, _)| row.1 != LOMBOK_REWRITE)
        .collect()
}

fn rows_of(fixture: &str, with_classes: bool) -> BTreeMap<Row, usize> {
    rows_with(fixture, with_classes, &[])
}

/// The rows of a run that leaves no check to Error Prone.
fn answered(fixture: &str, settings: &[&str]) -> BTreeMap<Row, usize> {
    let (rows, handed) = run(fixture, true, settings);
    assert_eq!(handed, BTreeSet::new());
    rows
}

fn rows_with(fixture: &str, with_classes: bool, settings: &[&str]) -> BTreeMap<Row, usize> {
    run(fixture, with_classes, settings).0
}

/// The rows of a run and the files it leaves checks to Error Prone in.
fn run(fixture: &str, with_classes: bool, settings: &[&str]) -> (BTreeMap<Row, usize>, BTreeSet<String>) {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let source = fixtures.join(fixture);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("nitpicker-engine-{fixture}-{}-{run}.json", std::process::id()));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg(&source)
        .args(["--rules", "_ErrorProne", "--lombok", "--out"])
        .arg(&out)
        .args(settings);
    if with_classes {
        command
            .arg("--classes")
            .arg(fixtures.join(format!("{fixture}-classes")));
    }
    let status = command.status().expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let handed = handed::handed_back(&report, &prefix)
        .into_iter()
        .map(|(file, _)| file)
        .collect();
    let findings = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] != CRASH);
    let rows = counted(findings.map(|finding| {
        let file = finding["file"].as_str().expect("file");
        (
            file.strip_prefix(&prefix).unwrap_or(file).to_string(),
            finding["rule"].as_str().expect("rule").to_string(),
            finding["line"].as_u64().expect("line"),
            finding["column"].as_u64().expect("column"),
        )
    }));
    (rows, handed)
}

#[test]
fn error_prone_checks_report_what_error_prone_reports_on_the_code_written_next_to_lombok() {
    let (found, handed) = run("errorprone-lombok", false, &[]);
    assert_eq!(handed, BTreeSet::new());
    let found: BTreeMap<Row, usize> = found
        .into_iter()
        .filter(|(row, _)| row.1 != "NullAway" && row.1 != LOMBOK_REWRITE)
        .collect();
    assert_eq!(found, expected("errorprone-lombok"));
}

#[test]
fn nothing_is_reported_where_only_lombok_generated_code_sits() {
    let generated = expected("errorprone-lombok-generated");
    let places: Vec<(&str, u64, u64)> = generated.keys().map(|row| (row.0.as_str(), row.2, row.3)).collect();
    let inside: Vec<Row> = engine_rows()
        .into_keys()
        .filter(|row| places.contains(&(row.0.as_str(), row.2, row.3)))
        .collect();
    assert!(inside.is_empty(), "reported inside generated code: {inside:?}");
    let kinds: std::collections::BTreeSet<&str> = generated.keys().map(|row| row.1.as_str()).collect();
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        [
            "RedundantNullCheck",
            "UnnecessarilyFullyQualified",
            "UnnecessarySemicolon"
        ]
    );
}

#[test]
fn error_prone_checks_see_the_members_lombok_wrote_into_the_class_files() {
    let found = answered("errorprone-lombok-members", &["--nullaway-packages", "crew"]);
    assert_eq!(found, expected("errorprone-lombok-members"));
}

#[test]
fn without_the_class_files_a_class_that_only_has_a_lombok_logger_is_not_a_utility_class() {
    let found = rows_of("errorprone-lombok-members", false);
    assert!(
        !found
            .keys()
            .any(|row| row.0 == "crew/Audit.java" && row.1 == "PrivateConstructorForUtilityClass")
    );
}

fn rewrite_rows(fixture: &str) -> Vec<(String, u64, u64, String)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-{fixture}-rewrites-{}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(fixtures.join(fixture))
        .args(["--rules", "_ErrorProne", "--lombok", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let _ = std::fs::remove_file(&out);
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let findings = report["findings"].as_array().expect("findings");
    let findings = findings.iter().filter(|finding| finding["rule"] == LOMBOK_REWRITE);
    let mut rows: Vec<(String, u64, u64, String)> = findings
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let name = file.rsplit('/').next().unwrap_or(file).to_string();
            let line = finding["line"].as_u64().expect("line");
            let column = finding["column"].as_u64().expect("column");
            (
                name,
                line,
                column,
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn every_place_lombok_rewrites_written_code_the_engine_does_not_model_is_listed() {
    let wanted = [
        (17, 1, "ExtensionMethod"),
        (21, 3, "Getter(lazy)"),
        (22, 3, "onX"),
        (25, 3, "Javadoc"),
        (45, 5, "Helper"),
    ];
    let on_demand = [(7, 1, "onX")];
    let row = |file: &str, (line, column, feature): &(u64, u64, &str)| {
        (file.to_string(), *line, *column, feature.to_string())
    };
    let constants = [(14, 3, "Javadoc")];
    let fixed = [(13, 3, "Javadoc")];
    let constants = constants.iter().map(|place| row("Constants.java", place));
    let fixed = fixed.iter().map(|place| row("Fixed.java", place));
    let on_demand = on_demand.iter().map(|place| row("OnDemand.java", place));
    let rewritten = wanted.iter().map(|place| row("Rewritten.java", place));
    let wanted: Vec<(String, u64, u64, String)> = constants.chain(fixed).chain(on_demand).chain(rewritten).collect();
    assert_eq!(rewrite_rows("errorprone-lombok-rewrites"), wanted);
}

#[test]
fn without_lombok_nothing_is_listed_as_rewritten() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-no-lombok-rewrites-{}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(fixtures.join("errorprone-lombok-rewrites"))
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report = std::fs::read_to_string(&out).expect("report");
    let _ = std::fs::remove_file(&out);
    assert!(!report.contains(LOMBOK_REWRITE));
}

#[test]
fn error_prone_checks_see_the_rewrites_the_engine_models() {
    let found = answered("errorprone-lombok-modelled", &[]);
    let listed: Vec<(&str, u64, u64)> = found
        .keys()
        .filter(|row| row.1 == LOMBOK_REWRITE)
        .map(|row| (row.0.as_str(), row.2, row.3))
        .collect();
    assert_eq!(
        listed,
        [
            ("shop/guava/Qualified.java", 6, 32),
            ("shop/nullpointerexception/Checks.java", 21, 34),
            ("shop/nullpointerexception/Checks.java", 45, 23)
        ]
    );
    let handed = |row: &Row| listed.iter().any(|(file, _, _)| *file == row.0);
    let compared: BTreeMap<Row, usize> = found
        .iter()
        .filter(|(row, _)| row.1 != "NullAway" && !handed(row))
        .map(|(row, count)| (row.clone(), *count))
        .collect();
    assert_eq!(compared, expected("errorprone-lombok-modelled"));
}

#[test]
fn without_the_class_files_a_documented_field_with_accessors_is_listed() {
    let found = rows_of("errorprone-lombok-modelled", false);
    let listed: Vec<(&str, u64)> = found
        .keys()
        .filter(|row| row.1 == LOMBOK_REWRITE)
        .map(|row| (row.0.as_str(), row.2))
        .collect();
    let wanted = [
        ("shop/Order.java", 18),
        ("shop/Order.java", 27),
        ("shop/Single.java", 17),
        ("shop/Single.java", 25),
        ("shop/Single.java", 45),
        ("shop/Single.java", 51),
        ("shop/guava/Qualified.java", 6),
    ];
    assert_eq!(
        listed,
        [
            &wanted[..],
            &[
                ("shop/nullpointerexception/Checks.java", 21),
                ("shop/nullpointerexception/Checks.java", 45)
            ]
        ]
        .concat()
    );
}

#[test]
fn null_away_reads_the_accessors_and_constructors_lombok_wrote() {
    let found = answered("errorprone-lombok-nullaway", &["--nullaway-packages", "shop"]);
    let compared: BTreeMap<Row, usize> = found
        .into_iter()
        .filter(|(row, _)| row.1 != "StringConcatToTextBlock")
        .collect();
    assert_eq!(compared, expected("errorprone-lombok-nullaway"));
}

#[test]
fn written_builder_classes_lombok_fills_in_resolve_or_go_back_to_error_prone() {
    let (found, handed) = run("errorprone-lombok-builders", true, &["--nullaway-packages", "kit"]);
    assert_eq!(
        handed.iter().collect::<Vec<_>>(),
        ["kit/Existing.java", "kit/Tagged.java"]
    );
    assert_eq!(found, expected("errorprone-lombok-builders"));
}

fn crash_rows(variables: &[&str]) -> Vec<(String, String)> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-lombok-crashes");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-lombok-crashes-{}-{}.json",
        std::process::id(),
        variables.len()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&fixture)
        .args(["--rules", "_ErrorProne", "--lombok", "--out"])
        .arg(&out)
        .args(variables)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", fixture.display());
    let findings = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == CRASH);
    let mut rows: Vec<(String, String)> = findings
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (
                file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn every_file_error_prone_crashes_on_is_listed_with_the_check() {
    let row = |file: &str, check: &str| (file.to_string(), check.to_string());
    let crashes = [
        row("shop/Bare.java", "AnnotationPosition"),
        row("shop/Checked.java", "StringConcatToTextBlock"),
        row("shop/Point.java", "StringConcatToTextBlock"),
        row("shop/Qualified.java", "UnnecessarilyFullyQualified"),
        row("shop/asserting/Failing.java", "AssertionFailureIgnored"),
        row("shop/quiet/Loud.java", "StringConcatToTextBlock"),
    ];
    assert_eq!(crash_rows(&[]), crashes);
}

#[test]
fn before_text_blocks_only_the_val_crash_is_listed() {
    let row = |file: &str, check: &str| (file.to_string(), check.to_string());
    let crashes = [
        row("shop/Bare.java", "AnnotationPosition"),
        row("shop/Qualified.java", "UnnecessarilyFullyQualified"),
        row("shop/asserting/Failing.java", "AssertionFailureIgnored"),
    ];
    assert_eq!(crash_rows(&["--release", "11"]), crashes);
}
