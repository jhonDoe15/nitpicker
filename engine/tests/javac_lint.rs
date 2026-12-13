//! Runs `_JavacLint` on the folders of `tests/fixtures/javac-lint` and compares what it reports with the
//! warnings `javac` gives for the same sources (`-Xlint:rawtypes,unchecked,deprecation,removal,cast` and the categories
//! on by default, `--release 21`, or N for a folder whose name starts with `release<N>`). `parity/javac/lint.sh` writes the expected rows. Rows are
//! compared as a multiset of file, line, rule and text, except the categories a file is handed back for, which
//! must be the ones `HANDED_BACK` lists.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

type Row = (String, u64, String, String);

/// The files whose answers depend on what the engine does not work out, and the categories they leave to javac.
const HANDED_BACK: &[(&str, &str)] = &[
    ("cast/p/Anon.java", "unchecked"),
    ("cast/p/C.java", "unchecked"),
    ("cast/p/Outer.java", "cast"),
    ("cast/p/Outer.java", "unchecked"),
    ("cast/p/Unsure.java", "cast"),
    ("deprecation/q/Elements.java", "deprecation"),
    ("deprecation/q/Elements.java", "removal"),
    ("deprecation/use/TagUse.java", "deprecation"),
    ("deprecation/use/TagUse.java", "removal"),
    ("deprecation/use/Uses.java", "unchecked"),
    ("imports/b/User.java", "deprecation"),
    ("imports/b/User.java", "removal"),
    ("imports/b/User2.java", "deprecation"),
    ("imports/b/User2.java", "removal"),
    ("members/m/Patterns.java", "deprecation"),
    ("members/m/Patterns.java", "removal"),
    ("members/m/Patterns.java", "unchecked"),
    ("members/m/Use.java", "unchecked"),
    ("raw/p/Basics.java", "unchecked"),
    ("raw/p/ClassArguments.java", "unchecked"),
    ("raw/p/Inner.java", "unchecked"),
    ("raw/p/Places.java", "unchecked"),
    ("raw/p/Supers.java", "unchecked"),
    ("raw/q/References.java", "rawtypes"),
    ("raw/q/References.java", "unchecked"),
    ("release8/b/User.java", "deprecation"),
    ("release8/b/User.java", "removal"),
    ("release8/b/User2.java", "deprecation"),
    ("release8/b/User2.java", "removal"),
    ("unchecked/r/Handed.java", "cast"),
    ("unchecked/r/Handed.java", "unchecked"),
    ("unchecked/u/Handed.java", "cast"),
    ("unchecked/u/Handed.java", "unchecked"),
];

fn found_in(case: &Path, name: &str) -> (Vec<Row>, BTreeSet<(String, String)>) {
    let out = std::env::temp_dir().join(format!("nitpicker-engine-javac-lint-{name}-{}.json", std::process::id()));
    let digits: String = name.strip_prefix("release").unwrap_or_default().chars().take_while(char::is_ascii_digit).collect();
    let release = if digits.is_empty() { "21".to_string() } else { digits };
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg(case).args(["--rules", "_JavacLint", "--release", &release, "--out"]).arg(&out).status().expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", case.display());
    let text = |finding: &serde_json::Value, key: &str| finding[key].as_str().expect("text").to_string();
    let relative = |file: String| format!("{name}/{}", file.strip_prefix(&prefix).unwrap_or(&file));
    let rows = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| (relative(text(finding, "file")), finding["line"].as_u64().expect("line"), text(finding, "rule"), text(finding, "message")))
        .collect();
    let mut handed = BTreeSet::new();
    for hand_back in report["handBacks"].as_array().map(Vec::as_slice).unwrap_or_default() {
        for rule in hand_back["rules"].as_array().expect("rules") {
            handed.insert((relative(text(hand_back, "file")), rule.as_str().expect("rule").to_string()));
        }
    }
    (rows, handed)
}

fn counted(rows: impl IntoIterator<Item = Row>) -> BTreeMap<Row, i64> {
    let mut counts = BTreeMap::new();
    for row in rows {
        *counts.entry(row).or_insert(0) += 1;
    }
    counts
}

#[test]
fn lint_warnings_are_the_ones_javac_gives() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let expected: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(root.join("expected").join("javac-lint.json")).expect("expected")).expect("rows");
    let (mut found, mut handed) = (Vec::new(), BTreeSet::new());
    for case in std::fs::read_dir(root.join("fixtures").join("javac-lint")).expect("fixtures") {
        let case = case.expect("entry").path();
        let name = case.file_name().and_then(|name| name.to_str()).expect("name").to_string();
        let (rows, files) = found_in(&case, &name);
        found.extend(rows);
        handed.extend(files);
    }
    let listed: BTreeSet<(String, String)> = HANDED_BACK.iter().map(|(file, rule)| (file.to_string(), rule.to_string())).collect();
    assert_eq!(handed, listed, "hand-backs");
    let kept = |row: &Row| !handed.contains(&(row.0.clone(), row.2.clone()));
    let mut diff = counted(expected.iter().filter(|row| kept(row)).cloned());
    for (row, count) in counted(found.into_iter().filter(|row| kept(row))) {
        *diff.entry(row).or_insert(0) -= count;
    }
    let missed: Vec<_> = diff.iter().filter(|(_, count)| **count > 0).collect();
    let extra: Vec<_> = diff.iter().filter(|(_, count)| **count < 0).collect();
    assert!(missed.is_empty() && extra.is_empty(), "missed {missed:?}, extra {extra:?}");
    assert!(expected.len() > 200);
}
