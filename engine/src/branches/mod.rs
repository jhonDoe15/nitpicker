//! Branches of a function that do the same, start or end alike, and guards that can be one.
mod arms;
mod ends;
mod guards;
mod names;
#[cfg(test)]
mod tests;
mod text;

use crate::near::keys::digest;
use crate::near::tree::{Text, Tree, size_of};
use arms::{Arm, Group, Kind, branch_groups};
use ends::shared_ends;
use guards::apart::unguarded_runs;
use guards::reading::tests_type;
use names::own_key;
use std::collections::{HashMap, HashSet};

/// A function whose branches are compared.
pub struct Function<'t> {
    pub file: &'t str,
    pub tree: &'t Tree,
    /// The names whose address the function takes, so that a call may change them.
    pub addressed: HashSet<Text>,
}

pub struct Found {
    /// What tells the finding apart from the others of its function.
    pub identity: String,
    pub line: Option<i64>,
    pub subject: String,
    pub fix: String,
    /// Whether the branches are the same, not only alike in part.
    pub is_repeat: bool,
}

const MIN_BLOCK_NODES: usize = 3;
const SHORT_KEY: usize = 12;

fn short_digest(key: &str) -> String {
    let mut digest = digest(key);
    digest.truncate(SHORT_KEY);
    digest
}

fn is_comparable(group: &Group, at: usize) -> bool {
    let arm = &group.arms[at];
    let before = at.checked_sub(1).map(|before| &group.arms[before]);
    let is_entered_from_above = before.is_some_and(|before| before.falls_through && size_of(before.body) > 1);
    let least = if arm.body.is("block") { MIN_BLOCK_NODES } else { 1 };
    !arm.falls_through
        && !is_entered_from_above
        && !tests_type(&arm.tests(), arm.condition)
        && size_of(arm.body) >= least
}

/// The arms of each body that more than one arm has, with the key of the body.
fn equal_arms(group: &Group) -> Vec<(String, Vec<usize>)> {
    let comparable: Vec<usize> = (0..group.arms.len()).filter(|at| is_comparable(group, *at)).collect();
    if comparable.len() < 2 {
        return Vec::new();
    }
    let mut classes: HashMap<String, Vec<usize>> = HashMap::new();
    for at in comparable {
        classes.entry(own_key(group.arms[at].body)).or_default().push(at);
    }
    let mut equal: Vec<_> = classes.into_iter().filter(|(_, arms)| arms.len() > 1).collect();
    equal.sort_by_key(|(_, arms)| arms[0]);
    equal
}

fn are_consecutive(arms: &[usize]) -> bool {
    arms.windows(2).all(|pair| pair[1] == pair[0] + 1)
}

/// Whether another tool of the language reports these arms.
fn is_left_to_tool(file: &str, group: &Group, arms: &[usize]) -> bool {
    match file.rsplit_once('.') {
        Some((_, "java")) => group.kind == Kind::Ternary || (group.kind == Kind::If && group.arms.len() == 2),
        Some((_, "go")) => !group.node.value_is("select"),
        Some((_, "py")) => {
            let all_tested = || arms.iter().all(|at| group.arms[*at].condition.is_some());
            group.kind == Kind::If && all_tested() && are_consecutive(arms)
        }
        _ => false,
    }
}

fn repeats_in(file: &str, group: &Group, equal: Vec<(String, Vec<usize>)>) -> Vec<Found> {
    let reported = equal
        .into_iter()
        .filter(|(_, arms)| !is_left_to_tool(file, group, arms));
    reported
        .flat_map(|(key, arms)| {
            let runs = if group.kind == Kind::If {
                unguarded_runs(&group.arms, &arms)
            } else {
                vec![arms]
            };
            let identity = format!("{}:{}", group.kind.name(), short_digest(&key));
            runs.into_iter().map(move |run| (identity.clone(), run))
        })
        .map(|(identity, run)| {
            let arms: Vec<&Arm> = run.iter().map(|at| &group.arms[*at]).collect();
            let (subject, fix) = text::repeated(file, group, &arms, are_consecutive(&run));
            Found {
                identity,
                line: arms[1].start,
                subject,
                fix,
                is_repeat: true,
            }
        })
        .collect()
}

fn found_in(function: &Function, group: &Group) -> Vec<Found> {
    let equal = equal_arms(group);
    if !equal.is_empty() {
        return repeats_in(function.file, group, equal);
    }
    shared_ends(group, function)
        .iter()
        .map(|shared| {
            let (subject, fix) = text::shared(group, shared);
            Found {
                identity: format!("{}:{}:{}", group.kind.name(), shared.end.name(), shared.count),
                line: group.node.start,
                subject,
                fix,
                is_repeat: false,
            }
        })
        .collect()
}

/// The branches of the function that repeat each other, in the order of the source, then its guards.
pub fn branch_findings(function: &Function) -> Vec<Found> {
    let groups = branch_groups(function.tree);
    if groups.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<Found> = groups.iter().flat_map(|group| found_in(function, group)).collect();
    found.extend(guards::guard_findings(function.file, function.tree));
    found
}
