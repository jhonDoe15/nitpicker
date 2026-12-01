//! Runs `_JavacLint` on the folders of `tests/fixtures/javac-lint` and compares what it reports with the
//! warnings `javac` 21 gives for the same sources (`-Xlint:rawtypes`). `parity/javac/lint.sh` writes the
//! expected rows. Rows are compared as a multiset of file, line, rule and text.
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

type Row = (String, u64, String, String);

fn found_in(case: &Path, name: &str) -> Vec<Row> {
    let out = std::env::temp_dir().join(format!("nitpicker-engine-javac-lint-{name}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).arg(case).args(["--rules", "_JavacLint", "--release", "21", "--out"]).arg(&out).status().expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", case.display());
    let text = |finding: &serde_json::Value, key: &str| finding[key].as_str().expect("text").to_string();
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = text(finding, "file");
            let file = format!("{name}/{}", file.strip_prefix(&prefix).unwrap_or(&file));
            (file, finding["line"].as_u64().expect("line"), text(finding, "rule"), text(finding, "message"))
        })
        .collect()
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
    let mut found = Vec::new();
    for case in std::fs::read_dir(root.join("fixtures").join("javac-lint")).expect("fixtures") {
        let case = case.expect("entry").path();
        let name = case.file_name().and_then(|name| name.to_str()).expect("name").to_string();
        found.extend(found_in(&case, &name));
    }
    let mut diff = counted(expected.clone());
    for (row, count) in counted(found) {
        *diff.entry(row).or_insert(0) -= count;
    }
    let missed: Vec<_> = diff.iter().filter(|(_, count)| **count > 0).collect();
    let extra: Vec<_> = diff.iter().filter(|(_, count)| **count < 0).collect();
    assert!(missed.is_empty() && extra.is_empty(), "missed {missed:?}, extra {extra:?}");
    assert!(expected.len() > 30);
}
