//! The findings report of `typescript-lint` as rows, the short form the expected files hold: file, rule, line, column,
//! message, end line, end column, conditions, fix, suggestions, without the empty cells at the end. A file the engine
//! hands back is a row at 1:1 after the findings: `!parse` with the reason when it cannot read the file, `!types` with
//! the reason when the rules need types it has none for, `_HandBack` with the rules when it leaves only those.
use serde_json::{Value, json};

fn text(value: &Value) -> &str {
    value.as_str().expect("text")
}

fn finding(found: &Value) -> Vec<Value> {
    let data = &found["data"];
    let keys = ["file", "rule", "line", "column", "message", "endLine", "endColumn"];
    let mut row: Vec<Value> = keys.iter().map(|key| found[*key].clone()).collect();
    row.extend(
        ["conditions", "fix", "suggestions"]
            .iter()
            .map(|key| data[*key].clone()),
    );
    while row.last().is_some_and(Value::is_null) {
        row.pop();
    }
    row
}

fn hand_back(handed: &Value) -> Vec<Value> {
    let rules: Vec<&str> = handed["rules"].as_array().expect("rules").iter().map(text).collect();
    let (rule, message) = match text(&handed["reason"]) {
        "unparsed" => ("!parse", handed["detail"].clone()),
        "no-types" => ("!types", handed["detail"].clone()),
        "not-answered" => ("_HandBack", json!(rules.join(","))),
        other => panic!("unknown reason {other}"),
    };
    vec![handed["file"].clone(), json!(rule), json!(1), json!(1), message]
}

pub fn rows(written: impl AsRef<[u8]>) -> Vec<Vec<Value>> {
    let report: Value = serde_json::from_slice(written.as_ref()).expect("json");
    let listed = |key: &str| {
        report[key]
            .as_array()
            .unwrap_or_else(|| panic!("no {key} in the report"))
            .clone()
    };
    listed("findings")
        .iter()
        .map(finding)
        .chain(listed("handBacks").iter().map(hand_back))
        .collect()
}
