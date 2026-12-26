use super::row::BodyShape;
use super::{Answer, Reach, Row};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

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

fn result(row: &Row) -> Option<&str> {
    row.traits.guard.as_deref().or(row.returns.as_deref())
}

fn group(members: &[&Row], reach: &Reach) -> Group {
    let exact = members.windows(2).all(|pair| pair[0].exact_key == pair[1].exact_key);
    let mut calls = Vec::new();
    let mut shared = None;
    for helper in members {
        let answers: Vec<Call> = members
            .iter()
            .filter(|other| other.id != helper.id)
            .map(|other| Call {
                from: other.id.clone(),
                helper: helper.id.clone(),
                answer: reach.ask(&other.file, helper),
            })
            .collect();
        let everyone = answers.iter().all(|call| matches!(call.answer, Answer::Yes { .. }));
        if everyone && exact && shared.is_none() {
            shared = Some(helper.id.clone());
        }
        calls.extend(answers);
    }
    Group {
        members: members.iter().map(|row| row.id.clone()).collect(),
        exact,
        shared,
        calls,
    }
}

fn by_result(members: Vec<&Row>) -> Vec<Vec<&Row>> {
    let written: BTreeSet<&str> = members.iter().filter_map(|row| result(row)).collect();
    if written.len() < 2 {
        return vec![members];
    }
    written
        .iter()
        .map(|one| members.iter().copied().filter(|row| result(row) == Some(one)).collect())
        .collect()
}

pub fn groups(rows: &[Row], reach: &Reach) -> Vec<Group> {
    let mut alike: BTreeMap<(&str, Option<&str>), Vec<&Row>> = BTreeMap::new();
    for row in rows.iter().filter(|row| usable(row)) {
        alike
            .entry((&row.key, row.traits.guard.as_deref()))
            .or_default()
            .push(row);
    }
    let alike: Vec<Vec<&Row>> = alike
        .into_values()
        .flat_map(by_result)
        .filter(|members| members.len() > 1)
        .collect();
    let mut found: Vec<Group> = alike.par_iter().map(|members| group(members, reach)).collect();
    found.sort_by(|left, right| left.members.cmp(&right.members));
    found
}
