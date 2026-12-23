use super::{Answer, Reach, Row};
use super::row::BodyShape;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
pub struct Call {
    pub from: String,
    pub helper: String,
    #[serde(flatten)]
    pub answer: Answer,
}

#[derive(Debug, Serialize)]
pub struct Group {
    pub members: Vec<String>,
    pub exact: bool,
    pub shared: Option<String>,
    pub calls: Vec<Call>,
}

fn usable(row: &Row) -> bool {
    !row.traits.generated && !row.traits.identity && !row.traits.instance && row.shape == BodyShape::Logic
}

fn guards_differ(row: &Row) -> String {
    row.traits.guard.clone().unwrap_or_default()
}

fn group(members: &[&Row], reach: &Reach) -> Group {
    let exact = members.windows(2).all(|pair| pair[0].exact_key == pair[1].exact_key);
    let mut calls = Vec::new();
    let mut shared = None;
    for helper in members {
        let answers: Vec<Call> = members
            .iter()
            .filter(|other| other.id != helper.id)
            .map(|other| Call { from: other.id.clone(), helper: helper.id.clone(), answer: reach.ask(&other.file, helper) })
            .collect();
        let everyone = answers.iter().all(|call| matches!(call.answer, Answer::Yes { .. }));
        if everyone && shared.is_none() {
            shared = Some(helper.id.clone());
        }
        calls.extend(answers);
    }
    Group { members: members.iter().map(|row| row.id.clone()).collect(), exact, shared, calls }
}

pub fn groups(rows: &[Row], reach: &Reach) -> Vec<Group> {
    let mut alike: BTreeMap<(&str, String), Vec<&Row>> = BTreeMap::new();
    for row in rows.iter().filter(|row| usable(row)) {
        alike.entry((&row.key, guards_differ(row))).or_default().push(row);
    }
    let results = |members: &[&Row]| {
        let mut written: Vec<&String> = members.iter().filter_map(|row| row.result.as_ref()).collect();
        written.sort();
        written.dedup();
        written.len() < 2
    };
    let mut found: Vec<Group> = alike
        .into_values()
        .filter(|members| members.len() > 1 && results(members))
        .map(|members| group(&members, reach))
        .collect();
    found.sort_by(|left, right| left.members.cmp(&right.members));
    found
}
