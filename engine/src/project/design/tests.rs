//! The cases that nitpicker's TypeScript answers too, for the languages whose designs it still judges.
use super::facts::{Contract, Facts};
use super::findings;
use crate::project::exceptions::Exceptions;
use crate::project::facts::unique;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

const CASES: &str = include_str!("../../../../shared/rules/design/fixtures/design-cases.json");
/// The lists whose rows the engine writes, as they are in a case.
const ROWS: [&str; 5] = ["depth", "unused", "needless", "steps", "unread"];

fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// The items of `base` with the changes of a case, where `null` takes a field away, each with what a case leaves out.
fn complete(base: &Value, changes: &Value, line: usize) -> Vec<Value> {
    let mut found: Vec<Map<String, Value>> = Vec::new();
    for item in items(base).iter().chain(items(changes)) {
        let item = item.as_object().expect("an item");
        match found.iter_mut().find(|known| known["id"] == item["id"]) {
            Some(known) => known.extend(item.clone()),
            None => found.push(item.clone()),
        }
    }
    let with_defaults = |mut item: Map<String, Value>| {
        item.retain(|_, value| !value.is_null());
        let file = item["id"].as_str().and_then(|id| id.split('#').next());
        let mut whole = json!({ "file": file, "line": line, "exported": true });
        whole.as_object_mut().expect("an item").extend(item);
        whole
    };
    (found.into_iter())
        .filter(|item| !item.contains_key("absent"))
        .map(with_defaults)
        .collect()
}

fn facts(case: &Value, cases: &[Value]) -> Facts {
    let is_base = |other: &&Value| other["rule"] == case["rule"] && other["name"] == case["like"];
    let base = cases.iter().find(is_base).unwrap_or(&Value::Null);
    let tests = case.get("tests").unwrap_or(&base["tests"]);
    let mut facts = json!({
        "types": complete(&base["types"], &case["types"], 1),
        "callables": complete(&base["callables"], &case["callables"], 2),
    });
    for list in ROWS {
        facts[list] = json!(items(&case[list]));
    }
    let lists = facts.as_object().expect("lists").values();
    let files: BTreeSet<String> = lists
        .flat_map(items)
        .filter_map(|item| Some(item["file"].as_str()?.to_string()))
        .collect();
    let role = |file: &String| {
        let is_test = items(tests).iter().any(|test| test == file);
        if is_test { "test" } else { "production" }
    };
    facts["modules"] = files
        .iter()
        .map(|file| json!({ "file": file, "role": role(file) }))
        .collect();
    serde_json::from_value(facts).expect("facts")
}

#[test]
fn finds_what_the_typescript_finds() {
    let cases: Value = serde_json::from_str(CASES).expect("the cases");
    let cases = items(&cases["cases"]);
    for case in cases {
        let contracts: Vec<Contract> = serde_json::from_value(json!(items(&case["protocols"]))).expect("protocols");
        let exceptions = Exceptions::read(&case["exceptions"]).expect("exceptions");
        let is_asked = |rule: &str| case["rule"] == rule;
        let mut rows = unique(findings(&facts(case, cases), &contracts, &exceptions, is_asked));
        rows.iter_mut().for_each(|row| row.tool = "structure".to_string());
        let rows = serde_json::to_value(rows).expect("json");
        assert_eq!(rows, case["findings"], "{}: {}", case["rule"], case["name"]);
    }
}
