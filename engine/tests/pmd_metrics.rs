//! PMD's counting rules (complexity, size, parameters, imports, public members, nested `if`s, switch density) at the
//! limits and options a ruleset sets. `expected/metrics/` holds what PMD reported, written by
//! `parity/pmd-coded-expected.py`.
mod handed;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = (String, String, u64, u64, String);

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    serde_json::from_str(&std::fs::read_to_string(path).expect("a file")).expect("json")
}

fn report(rules: &Path, name: &str) -> Value {
    let out = std::env::temp_dir().join(format!("nitpicker-metrics-{}-{name}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(tests().join("fixtures/pmd-metrics"))
        .args(["--rules", "_XPath", "--out"])
        .arg(&out)
        .arg("--xpath-rules")
        .arg(rules)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report = read(&out);
    let _ = std::fs::remove_file(&out);
    report
}

fn rows(report: &Value) -> Vec<Row> {
    let root = format!("{}/", tests().join("fixtures/pmd-metrics").display());
    let text = |value: &Value| value.as_str().expect("text").to_string();
    let mut rows: Vec<Row> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|found| {
            (
                text(&found["file"]).replacen(&root, "", 1),
                text(&found["rule"]),
                found["line"].as_u64().expect("line"),
                found["column"].as_u64().expect("column"),
                text(&found["message"]),
            )
        })
        .collect();
    rows.sort();
    rows
}

fn expected(name: &str) -> Vec<Row> {
    read(&tests().join(format!("expected/metrics/{name}.json")))
}

fn found(name: &str) -> Vec<Row> {
    rows(&report(&tests().join(format!("rules/metrics/{name}.json")), name))
}

#[test]
fn counting_rules_report_what_pmd_reports_with_options_and_at_the_defaults() {
    for name in ["options", "asserts", "defaults"] {
        assert_eq!(found(name), expected(name), "{name}");
    }
}

/// `limits-pmd-wrong.json` and `limits-pmd-missed.json` hold what PMD gets wrong and what is right instead, listed as
/// known upstream bugs in `docs/internals/engine/java.md`.
#[test]
fn counting_rules_report_what_pmd_reports_at_low_limits_but_for_its_bugs() {
    let (mut right, wrong) = (expected("limits"), expected("limits-pmd-wrong"));
    let before = right.len();
    right.retain(|row| !wrong.contains(row));
    assert_eq!(before - right.len(), wrong.len());
    right.extend(expected("limits-pmd-missed"));
    right.sort();
    assert_eq!(found("limits"), right);
}

/// Whether a rule that a project ruleset gives these properties is handed back to PMD for every file.
fn is_handed_back(rule: &str, properties: Value) -> bool {
    let listed: Vec<Value> = read(&tests().join("rules/metrics/defaults.json"));
    let mut written = listed
        .into_iter()
        .find(|listed| listed["name"] == rule)
        .expect("the rule");
    let name = properties
        .to_string()
        .replace(|sign: char| !sign.is_ascii_alphanumeric(), "");
    written["properties"] = properties;
    written["vouch"] = json!(true);
    let path = std::env::temp_dir().join(format!("nitpicker-metrics-{}-{name}-rules.json", std::process::id()));
    std::fs::write(&path, json!([written]).to_string()).expect("rules");
    let report = report(&path, &name);
    let _ = std::fs::remove_file(&path);
    let files = handed::handed_back(&report, "").len();
    assert!(files == 0 || files == 8 && rows(&report).is_empty(), "{files} files");
    files > 0
}

fn is_refused(rule: &str, property: &str, value: &str) -> bool {
    is_handed_back(rule, json!({ property: { "type": "", "value": value } }))
}

#[test]
fn a_property_the_engine_does_not_read_hands_the_rule_back() {
    let limits: Vec<Value> = read(&tests().join("rules/metrics/limits.json"));
    for rule in &limits {
        let name = rule["name"].as_str().expect("name");
        for limit in rule["properties"].as_object().expect("properties").keys() {
            assert!(is_refused(name, limit, "0"), "{name} {limit}");
            assert!(!is_refused(name, limit, " 3 "), "{name} {limit}");
        }
        assert!(is_refused(name, "unknown", "3"), "{name}");
    }
    for value in ["-1", "many", ""] {
        assert!(is_refused("NPathComplexity", "reportLevel", value), "{value}");
    }
    for value in ["ignoreBooleanPaths|considerAssert", "other", " "] {
        assert!(is_refused("CyclomaticComplexity", "cycloOptions", value), "{value}");
        assert!(is_refused("NcssCount", "ncssOptions", value), "{value}");
    }
    assert!(!is_refused(
        "CyclomaticComplexity",
        "cycloOptions",
        "ignoreBooleanPaths, considerAssert"
    ));
    assert!(!is_refused("NcssCount", "ncssOptions", "countImports"));
}
