//! `repeated-caller-step` (#4999): every caller does the same one thing to the result, so the function can do it.
use super::production;
use crate::context::calls::{Call, Function, Use};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const FEWEST_CALLS: usize = 3;
const FEWEST_FILES: usize = 2;
const DEFAULTS: &[&str] = &["??", "||"];

#[derive(Debug, Deserialize, Serialize)]
pub struct Repeated {
    pub file: String,
    pub line: usize,
    pub name: String,
    pub step: Step,
    pub calls: usize,
    pub files: usize,
    pub exported: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Step {
    /// Every caller falls back to the same constant.
    Default { operator: String, value: String },
    /// Every caller hands the result to the same project function, with the same constants beside it.
    Passed { into: String, file: String },
}

type Known<'f> = HashMap<(&'f str, &'f str), &'f Function>;

fn hook(name: &str) -> bool {
    let after = name.strip_prefix("use").and_then(|rest| rest.chars().next());
    after.is_some_and(|first| first.is_ascii_uppercase())
}

/// The one use every call makes of the result.
fn shared<'f>(calls: &[&'f Call]) -> Option<&'f Use> {
    let mut uses = calls.iter().map(|call| match call.uses.as_slice() {
        [only] if !call.apart => Some(only),
        _ => None,
    });
    let first = uses.next()??;
    uses.all(|other| other == Some(first)).then_some(first)
}

/// Whether the step function gives something back and mostly works on this function's results: a function that many
/// others share, such as one that writes a response, is not part of this one.
fn belongs(step: &Function, function: &Function, calls: usize) -> bool {
    let production: Vec<&Call> = step.calls.iter().filter(|call| !call.test).collect();
    step.incomplete.is_none()
        && production.len() <= calls * 2
        && production.iter().any(|call| !call.uses.is_empty())
        && (!hook(&step.name) || hook(&function.name))
}

fn step(function: &Function, calls: &[&Call], known: &Known) -> Option<Step> {
    match shared(calls)? {
        Use::Default {
            operator,
            value: Some(value),
        } if DEFAULTS.contains(&operator.as_str()) && !matches!(&**value, "undefined" | "null") => {
            Some(Step::Default {
                operator: operator.clone(),
                value: value.to_string(),
            })
        }
        Use::Passed {
            into,
            file: Some(file),
            others,
            ..
        } if others.iter().all(Option::is_some) => {
            let found = known.get(&(file.as_str(), into.as_str()))?;
            belongs(found, function, calls.len()).then(|| Step::Passed {
                into: into.clone(),
                file: file.clone(),
            })
        }
        _ => None,
    }
}

pub fn steps(functions: &[Function], tests: &HashSet<&str>) -> Vec<Repeated> {
    let known: Known = functions
        .iter()
        .map(|one| ((one.file.as_str(), one.name.as_str()), one))
        .collect();
    let judged = functions.iter().filter_map(|function| {
        let calls = production(function, tests)?;
        let files: HashSet<&str> = calls.iter().map(|call| call.file.as_str()).collect();
        if calls.len() < FEWEST_CALLS || files.len() < FEWEST_FILES {
            return None;
        }
        Some(Repeated {
            file: function.file.clone(),
            line: function.line,
            name: function.name.clone(),
            step: step(function, &calls, &known)?,
            calls: calls.len(),
            files: files.len(),
            exported: function.exported,
        })
    });
    judged.collect()
}
