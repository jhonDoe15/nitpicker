//! Runs the engine's `Checkstyle` rule on small Java fixtures and compares its findings with what Checkstyle 13.5.0
//! reported for the same files with the formatted configuration a Java run writes.
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, u64, String);

fn counted(rows: impl IntoIterator<Item = Row>) -> BTreeMap<Row, usize> {
    let mut counts = BTreeMap::new();
    for row in rows {
        *counts.entry(row).or_default() += 1;
    }
    counts
}

fn findings(fixture: &str) -> BTreeMap<Row, usize> {
    findings_of("Checkstyle", fixture)
}

fn findings_of(rule: &str, fixture: &str) -> BTreeMap<Row, usize> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let source = root.join("fixtures").join(fixture);
    let out = std::env::temp_dir().join(format!("nitpicker-engine-{rule}-{fixture}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&source)
        .args(["--rules", rule, "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    counted(report["findings"].as_array().expect("findings").iter().map(|finding| {
        let file = Path::new(finding["file"].as_str().expect("file"));
        (
            file.file_name().expect("name").to_string_lossy().into_owned(),
            finding["rule"].as_str().expect("rule").to_string(),
            finding["line"].as_u64().expect("line"),
            finding["column"].as_u64().unwrap_or(0),
            finding["message"].as_str().expect("message").to_string(),
        )
    }))
}

fn expected(name: &str) -> BTreeMap<Row, usize> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/expected")
        .join(format!("{name}.json"));
    let rows: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(file).expect("expected")).expect("rows");
    counted(rows)
}

fn assert_same(found: &BTreeMap<Row, usize>, expected: &BTreeMap<Row, usize>) {
    let missed: Vec<&Row> = expected
        .keys()
        .filter(|row| found.get(*row) != expected.get(*row))
        .collect();
    let extra: Vec<&Row> = found.keys().filter(|row| !expected.contains_key(*row)).collect();
    assert!(
        missed.is_empty() && extra.is_empty(),
        "missed {missed:#?}\nextra {extra:#?}"
    );
}

#[test]
fn same_as_checkstyle() {
    assert_same(&findings("checkstyle"), &expected("checkstyle"));
}

#[test]
fn added_checks_are_the_same_as_checkstyle() {
    assert_same(
        &findings_of("CheckstyleAdded", "checkstyle-added"),
        &expected("checkstyle-added"),
    );
}

#[test]
fn added_checks_read_what_stops_checkstyle() {
    let row = |file: &str, line, column, check: &str, message: &str| {
        let check = format!("com.puppycrawl.tools.checkstyle.checks.{check}Check");
        (file.to_string(), check, line, column, message.to_string())
    };
    let modifier = "Redundant 'public' modifier.";
    let rows = [
        row("AnonymousBody.java", 4, 13, "modifier.RedundantModifier", modifier),
        row("AnonymousBody.java", 8, 13, "modifier.RedundantModifier", modifier),
        row(
            "UnnamedPackage.java",
            3,
            1,
            "imports.RedundantImport",
            "Duplicate import to line 2 - a.Name.",
        ),
    ];
    assert_same(
        &findings_of("CheckstyleAdded", "checkstyle-added-upstream"),
        &counted(rows),
    );
}

#[test]
fn layout_is_the_same_as_checkstyle() {
    for (rule, name) in [
        ("CheckstyleLayout2", "checkstyle-layout-2"),
        ("CheckstyleLayout4", "checkstyle-layout-4"),
    ] {
        assert_same(&findings_of(rule, "checkstyle-layout"), &expected(name));
    }
}

#[test]
fn layout_without_a_width_leaves_out_indentation() {
    let mut without_indentation = expected("checkstyle-layout-4");
    without_indentation.retain(|(_, rule, ..), _| !rule.ends_with(".indentation.IndentationCheck"));
    assert_same(
        &findings_of("CheckstyleLayout", "checkstyle-layout"),
        &without_indentation,
    );
}

#[test]
fn layout_hands_back_a_file_with_a_comment_it_cannot_read() {
    let rows = findings_of("CheckstyleLayout4", "checkstyle-layout-unread");
    let found: Vec<_> = rows
        .keys()
        .map(|(file, rule, line, ..)| (file.as_str(), rule.as_str(), *line))
        .collect();
    assert_eq!(found, [("EmptyLink.java", "CheckstyleUnparsed", 1)]);
}

#[test]
fn naming_exceptions() {
    let rows = findings("naming-words");
    let lines = |check: &str| {
        rows.keys()
            .filter(|(_, rule, ..)| rule.ends_with(check))
            .map(|(_, _, line, ..)| *line)
            .collect::<Vec<_>>()
    };
    assert_eq!(lines("GoogleNonConstantFieldNameCheck"), [2, 3]);
    assert_eq!(lines("MethodNameCheck"), [17, 18, 19]);
    assert_eq!(
        lines("AbbreviationAsWordInNameCheck"),
        [4, 7, 8, 9, 20, 21, 22, 23, 24, 25, 26, 27]
    );
}

#[test]
fn type_name_skips_nested_test_groups() {
    let rows = findings("naming-nested");
    let lines: Vec<u64> = rows
        .keys()
        .filter(|(_, rule, ..)| rule.ends_with("TypeNameCheck"))
        .map(|(_, _, line, ..)| *line)
        .collect();
    assert_eq!(lines, [17, 22]);
}
