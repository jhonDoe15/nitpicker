//! PMD's counting rules (complexity, size, parameters, imports, public members, nested `if`s, switch density) at the
//! limits and options a ruleset sets. `expected/metrics/` holds what PMD reported, written by
//! `parity/pmd-coded-expected.py`.
mod handed;
mod pmd_rows;

use pmd_rows::{Fixture, read, tests};
use serde_json::{Value, json};

const FIXTURE: Fixture = Fixture("metrics");

#[test]
fn counting_rules_report_what_pmd_reports_with_options_and_at_the_defaults() {
    for name in ["options", "asserts", "defaults"] {
        assert_eq!(FIXTURE.found(name), FIXTURE.expected(name), "{name}");
    }
}

/// `limits-pmd-wrong.json` and `limits-pmd-missed.json` hold what PMD gets wrong and what is right instead, listed as
/// known upstream bugs in `docs/internals/engine/java.md`.
#[test]
fn counting_rules_report_what_pmd_reports_at_low_limits_but_for_its_bugs() {
    let (mut right, wrong) = (FIXTURE.expected("limits"), FIXTURE.expected("limits-pmd-wrong"));
    let before = right.len();
    right.retain(|row| !wrong.contains(row));
    assert_eq!(before - right.len(), wrong.len());
    right.extend(FIXTURE.expected("limits-pmd-missed"));
    right.sort();
    assert_eq!(FIXTURE.found("limits"), right);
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
    let report = FIXTURE.report(&path, &name);
    let _ = std::fs::remove_file(&path);
    let files = handed::handed_back(&report, "").len();
    assert!(
        files == 0 || files == 8 && FIXTURE.rows(&report).is_empty(),
        "{files} files"
    );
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
