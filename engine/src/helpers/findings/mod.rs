mod copies;
mod layers;

use super::{Answer, Group, Match, Reach, Row};
use serde_json::{Value, json};
use std::collections::HashMap;

const SPELLED: &str = "helper-spelled";
const ESTABLISHED: usize = 2;

pub type Rows<'r> = HashMap<&'r str, &'r Row>;

fn finding(row: (&str, &str, i64), message: String, subject: String) -> Value {
    let (rule, file, line) = row;
    json!({
        "file": file,
        "rule": rule,
        "line": line,
        "column": 1,
        "message": message,
        "data": { "subject": subject },
    })
}

fn spelled(rows: &Rows, matches: &[Match]) -> Vec<Value> {
    let fitting = |one: &&Match| {
        let typed = one
            .arguments
            .iter()
            .all(|argument| argument.pure && argument.fits != Some(false));
        typed && one.callers >= ESTABLISHED && matches!(one.answer, Answer::Yes { .. })
    };
    let told = |one: &Match| {
        let helper = rows.get(one.helper.as_str())?;
        let message = format!(
            "Spells out `{}` of {}, which this file can call.",
            helper.name, helper.file
        );
        Some(finding((SPELLED, &one.file, one.line), message, one.helper.clone()))
    };
    matches.iter().filter(fitting).filter_map(told).collect()
}

pub fn findings(rows: &[Row], groups: &[Group], matches: &[Match], reach: &Reach) -> Value {
    let by_id: Rows = rows.iter().rev().map(|row| (row.id.as_str(), row)).collect();
    let mut found = copies::copies(&by_id, groups, reach);
    found.extend(spelled(&by_id, matches));
    Value::Array(found)
}
