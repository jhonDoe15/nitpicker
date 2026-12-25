//! The priority SpotBugs 4.9.8 gives the null patterns of the engine's flow pass, on the fixtures
//! `tests/expected/spotbugs-null-priority.json` lists: file, pattern, line, message and priority of each finding.
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, String, u64);

fn found(case: &Path, name: &str, patterns: &BTreeSet<String>) -> Vec<Row> {
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-null-priority-{name}-{}.json",
        std::process::id()
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(case)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", case.display());
    let text = |finding: &serde_json::Value, key: &str| finding[key].as_str().expect("text").to_string();
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| patterns.contains(&text(finding, "rule")))
        .map(|finding| {
            let file = text(finding, "file");
            let file = format!("{name}/{}", file.strip_prefix(&prefix).unwrap_or(&file));
            let line = finding["line"].as_u64().expect("line");
            (
                file,
                text(finding, "rule"),
                line,
                text(finding, "message"),
                finding["data"]["priority"].as_u64().unwrap_or(0),
            )
        })
        .collect()
}

#[test]
fn null_patterns_have_the_priority_spotbugs_gives() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let text = std::fs::read_to_string(root.join("expected").join("spotbugs-null-priority.json")).expect("expected");
    let mut expected: Vec<Row> = serde_json::from_str(&text).expect("rows");
    expected.sort();
    let cases: BTreeSet<String> = expected
        .iter()
        .filter_map(|row| row.0.split('/').next().map(String::from))
        .collect();
    let patterns: BTreeSet<String> = expected.iter().map(|row| row.1.clone()).collect();
    let mut seen = Vec::new();
    for name in &cases {
        seen.extend(found(
            &root.join("fixtures").join("spotbugs").join(name),
            name,
            &patterns,
        ));
    }
    seen.sort();
    let missed: Vec<&Row> = expected.iter().filter(|row| !seen.contains(row)).collect();
    let extra: Vec<&Row> = seen.iter().filter(|row| !expected.contains(row)).collect();
    assert!(
        missed.is_empty() && extra.is_empty(),
        "missed {missed:?}, extra {extra:?}"
    );
}
