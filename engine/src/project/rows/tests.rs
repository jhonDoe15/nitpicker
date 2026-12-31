//! The cases that nitpicker's TypeScript answers too: identities and whole reports, byte for byte.
use super::ruled::RuleRows;
use super::{Anchor, Classification, Location, Metric, Report, Row};
use crate::project::exceptions::Exceptions;
use crate::project::identity::{Occurrences, declaration_line, hash, name_free_hash};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize)]
struct NameFree {
    text: String,
    name: String,
    hash: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Written {
    name: String,
    repeated: Option<usize>,
    exceptions: Value,
    findings: Vec<Value>,
    failures: Vec<Value>,
    #[serde(default)]
    run_notes: Vec<Value>,
    lines: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ruled {
    exceptions: Value,
    report_only: String,
    inputs: Vec<Value>,
    findings: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cases {
    ruled: Option<Ruled>,
    hashes: BTreeMap<String, String>,
    name_free: Vec<NameFree>,
    declarations: BTreeMap<String, String>,
    reports: Vec<Written>,
}

const CASES: &str = include_str!("../../../../shared/report-output/engine/row-cases.json");

fn cases() -> Cases {
    serde_json::from_str(CASES).expect("row cases")
}

fn text(value: &Value) -> String {
    value.as_str().expect("text").to_string()
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|values| values.iter().map(text).collect())
        .unwrap_or_default()
}

fn number(value: &Value) -> Option<usize> {
    value.as_u64().map(|value| usize::try_from(value).expect("a line"))
}

fn row(written: &Value) -> Row {
    let optional = |value: &Value| value.as_str().map(String::from);
    let object = |key: &str| Some(&written[key]).filter(|value| value.is_object());
    Row {
        tool: text(&written["tool"]),
        rule: text(&written["rule"]),
        path: text(&written["path"]),
        identity: text(&written["identity"]),
        message: text(&written["message"]),
        classification: match written["classification"].as_str() {
            Some("enforceable") => Classification::Enforceable,
            Some("descriptive") => Classification::Descriptive,
            _ => Classification::ToolError,
        },
        metric: object("metric").map(|metric| Metric {
            name: text(&metric["name"]),
            value: metric["value"].as_f64().expect("a number"),
        }),
        symbol: optional(&written["symbol"]),
        labels: texts(&written["labels"]),
        anchor: object("anchor").map(|anchor| Anchor {
            key: text(&anchor["key"]),
            other_keys: texts(&anchor["otherKeys"]),
            move_key: optional(&anchor["moveKey"]),
        }),
        location: object("location").map(|at| Location {
            line: number(&at["line"]).expect("a line"),
            column: number(&at["column"]),
            end_line: number(&at["endLine"]),
        }),
        cause: object("cause").cloned(),
        allowed_form: optional(&written["allowedForm"]),
        ratchet: None,
    }
}

fn check(reports: Vec<Written>) {
    for written in reports {
        let mut report = Report::new("structure", true);
        for _ in 0..written.repeated.unwrap_or(1) {
            written.findings.iter().for_each(|finding| report.add(row(finding)));
        }
        written.failures.iter().for_each(|failure| report.fail(row(failure)));
        written
            .run_notes
            .iter()
            .for_each(|note| report.note(text(&note["message"])));
        let exceptions = Exceptions::read(&written.exceptions).expect("exceptions");
        let mut out = Vec::new();
        report.write(&exceptions, &mut out).expect("a report");
        let out = String::from_utf8(out).expect("text");
        let mut known = HashSet::new();
        let lines: Vec<&str> = out.split('\n').filter(|line| known.insert(*line)).collect();
        for (at, (found, expected)) in lines.iter().zip(&written.lines).enumerate() {
            assert_eq!(found, expected, "{}, line {at}", written.name);
        }
        assert_eq!(lines.len(), written.lines.len(), "{}", written.name);
    }
}

#[test]
fn hashes_what_an_identity_is_made_of() {
    let cases = cases();
    for (text, expected) in cases.hashes {
        assert_eq!(hash(&text), expected);
    }
    for NameFree { text, name, hash } in cases.name_free {
        assert_eq!(name_free_hash(&text, &name), hash, "{text:?} without {name:?}");
    }
    for (text, line) in cases.declarations {
        assert_eq!(declaration_line(&text), line);
    }
}

#[test]
fn counts_each_key_from_one() {
    let mut occurrences = Occurrences::default();
    assert_eq!(["a", "b", "a"].map(|key| occurrences.next(key)), [1, 1, 2]);
}

#[test]
fn counts_and_words_the_findings_of_a_rule() {
    let Ruled {
        exceptions,
        report_only,
        inputs,
        findings,
    } = cases().ruled.expect("findings of a rule");
    let exceptions = Exceptions::read(&exceptions).expect("exceptions");
    let mut ruled = RuleRows::new(&exceptions, |rule| rule == report_only);
    let found: Vec<Row> = inputs
        .iter()
        .filter_map(|input| {
            let mut written = input.clone();
            written["tool"] = "structure".into();
            written["classification"] = "enforceable".into();
            written["location"] = input
                .get("line")
                .map_or(Value::Null, |line| serde_json::json!({ "line": line }));
            match number(&input["occurrence"]) {
                Some(counted) => ruled.counted(row(&written), counted),
                None => ruled.row(row(&written)),
            }
        })
        .collect();
    assert_eq!(serde_json::to_value(found).expect("json"), Value::from(findings));
}

#[test]
fn writes_the_reports_that_the_typescript_writes() {
    check(cases().reports);
}

#[test]
fn writes_the_reports_of_a_file() {
    if let Some(file) = std::env::var_os("NITPICKER_ROW_CASES") {
        let text = std::fs::read_to_string(file).expect("the cases");
        check(serde_json::from_str::<Cases>(&text).expect("row cases").reports);
    }
}

#[test]
fn fills_in_the_analyzer_and_leaves_out_metrics_nobody_records() {
    let written = |records_metrics: bool| {
        let mut report = Report::new("structure", records_metrics);
        report.add(Row::enforceable("rule", "a.ts", "id", "Message.").symbol("run").line(2));
        report.add(
            Row::descriptive("size", "a.ts", "run:lines", "lines for run")
                .metric("lines", 3.0)
                .symbol("run"),
        );
        report.add(
            Row::descriptive("size", "a.ts", "run:ratio", "ratio for run")
                .metric("ratio", f64::NAN)
                .symbol("run"),
        );
        let mut out = Vec::new();
        report.write(&Exceptions::default(), &mut out).expect("a report");
        serde_json::from_slice::<Value>(&out).expect("json")["findings"].clone()
    };
    let findings = written(true);
    assert_eq!(
        (findings.as_array().map(Vec::len), &findings[0]["tool"]),
        (Some(2), &Value::from("structure"))
    );
    assert_eq!(findings[1]["metrics"], serde_json::json!({ "lines": 3 }));
    assert_eq!(written(false).as_array().map(Vec::len), Some(1));
}
