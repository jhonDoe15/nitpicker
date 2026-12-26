//! Error Prone checks hardened against the context false positives of #4283: each fixture pairs the shapes no longer
//! reported with the nearest real defects, which still are. These depart from Error Prone on purpose (see the known
//! differences in docs/java-preset/error-prone-and-nullaway.md).
use std::path::Path;
use std::process::Command;

/// The sorted lines the engine reports for one check on a fixture folder under `fixtures/errorprone-fp`. A run that
/// fails or writes no report yields no lines, which no test expects.
fn lines(check: &str, fixture: &str, flags: &[&str]) -> Vec<u64> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-fp")
        .join(fixture);
    let out = std::env::temp_dir().join(format!(
        "nitpicker-ep-context-fp-{}-{fixture}-{check}.json",
        std::process::id()
    ));
    let ran = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(["--errorprone-only", check])
        .args(flags)
        .status()
        .is_ok_and(|status| status.success());
    let text = if ran {
        std::fs::read_to_string(&out).unwrap_or_default()
    } else {
        String::new()
    };
    let _ = std::fs::remove_file(&out);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let mut found: Vec<u64> = report["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|finding| finding["rule"] == check)
        .filter_map(|finding| finding["line"].as_u64())
        .collect();
    found.sort_unstable();
    found
}

#[test]
fn mockito_do_setup_skips_spring_spies() {
    assert_eq!(lines("MockitoDoSetup", "spring-spies", &[]), vec![27, 28, 29]);
}

#[test]
fn record_component_accessor_annotation_conflict_checks_only_the_canonical_constructor() {
    assert_eq!(
        lines("RecordComponentAccessorAnnotationConflict", "record-constructors", &[]),
        vec![20, 39, 39, 50]
    );
}

#[test]
fn inject_checks_skip_gradle_managed_types() {
    assert_eq!(
        lines("JavaxInjectOnAbstractMethod", "gradle-managed", &[]),
        vec![6, 42, 56]
    );
    assert_eq!(
        lines("InjectOnConstructorOfAbstractClass", "gradle-managed", &[]),
        vec![39]
    );
    assert_eq!(
        lines("UnnecessarilyVisible", "gradle-managed", &[]),
        vec![7, 40, 43, 46, 57]
    );
}

#[test]
fn unrecognised_javadoc_tag_skips_the_copies_lombok_puts_on_generated_accessors() {
    let classes = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone-fp/lombok-javadoc-classes");
    let flags = ["--lombok", "--classes", classes.to_str().expect("path")];
    assert_eq!(lines("UnrecognisedJavadocTag", "lombok-javadoc", &flags), vec![17, 27]);
}

#[test]
fn unused_nested_class_skips_member_classes_of_spring_conditions() {
    assert_eq!(
        lines("UnusedNestedClass", "spring-conditions", &[]),
        vec![13, 14, 33, 35]
    );
}

#[test]
fn check_return_value_skips_the_fluent_methods_lombok_writes() {
    let classes = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone-fp/lombok-builders-classes");
    let flags = [
        "--lombok",
        "--checkreturnvalue-packages",
        "fp",
        "--classes",
        classes.to_str().expect("path"),
    ];
    assert_eq!(lines("CheckReturnValue", "lombok-builders", &flags), vec![7, 9, 10, 11]);
}

#[test]
fn identifier_name_skips_names_that_are_the_serialized_form() {
    assert_eq!(
        lines("IdentifierName", "serialized-names", &[]),
        vec![6, 6, 15, 19, 24, 35]
    );
}

#[test]
fn null_away_skips_map_reads_of_entries_the_class_always_puts_in() {
    let flags = ["--nullaway-packages", "p"];
    assert_eq!(
        lines("NullAway", "map-fills", &flags),
        vec![30, 31, 32, 33, 33, 38, 53, 57, 75, 94, 94, 109]
    );
}
