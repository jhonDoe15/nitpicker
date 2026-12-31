//! Which arms with the same body can be one arm: no arm between them may have changed what their conditions read.
use super::reading::has_no_side_effects;
use crate::branches::arms::Arm;
use crate::near::tree::{Text, Tree};
use crate::near::walk::nodes;
use std::collections::HashSet;

/// The names and the fields of `this` that the condition reads, or none when it may change something.
fn inputs_of<'t>(arm: &Arm<'t>) -> Option<Vec<&'t Text>> {
    let Some(condition) = arm.condition else {
        return Some(Vec::new());
    };
    let is_own = |node: &Tree| node.is("member") && node.children.first().is_some_and(|owner| owner.is("this"));
    has_no_side_effects(condition).then(|| {
        let read = nodes(condition).into_iter();
        read.filter(|node| node.is("name") || is_own(node))
            .filter_map(|node| node.value.as_ref())
            .collect()
    })
}

type Subject<'t> = Vec<(&'static str, &'t str)>;

/// `x` or `this.x.y`.
fn subject_of(node: &Tree) -> Option<Subject<'_>> {
    let chain = nodes(node).into_iter().map(|node| {
        let is_link = node.is("name") || node.is("member") || node.is("this");
        is_link.then(|| (node.kind, node.value.as_deref().unwrap_or_default()))
    });
    chain.collect()
}

/// The subject and the literal of a condition like `x == 1`.
fn comparison_of<'t>(arm: &Arm<'t>) -> Option<(Subject<'t>, &'t Text)> {
    let condition = arm.condition.filter(|condition| condition.is("binary"))?;
    if !matches!(condition.value.as_deref(), Some("==" | "===")) {
        return None;
    }
    let literal = condition.children.get(1).filter(|right| right.is("literal"))?;
    Some((subject_of(condition.children.first()?)?, literal.value.as_ref()?))
}

/// Whether no two conditions of the two sides hold at once: they compare one subject with different literals.
fn are_exclusive(left: &[&Arm], right: &[&Arm]) -> bool {
    left.iter().all(|arm| {
        let own = comparison_of(arm);
        right.iter().all(|other| {
            let both = own.as_ref().zip(comparison_of(other));
            both.is_some_and(|(own, other)| own.0 == other.0 && own.1 != other.1)
        })
    })
}

fn are_independent(left: &[&Arm], right: &[&Arm]) -> bool {
    if are_exclusive(left, right) {
        return true;
    }
    let read: Option<Vec<_>> = left.iter().map(|arm| inputs_of(arm)).collect();
    let Some(read) = read else {
        return false;
    };
    let read: HashSet<&Text> = read.into_iter().flatten().collect();
    right
        .iter()
        .all(|arm| inputs_of(arm).is_some_and(|names| !names.iter().any(|name| read.contains(name))))
}

/// The arms of `equal` in runs that can each be one arm.
pub fn unguarded_runs(chain: &[Arm], equal: &[usize]) -> Vec<Vec<usize>> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    let mut last = None;
    for at in equal {
        let between: Vec<&Arm> = last
            .map_or(&chain[..0], |last: usize| &chain[last + 1..*at])
            .iter()
            .collect();
        let extends = runs.last_mut().filter(|run| {
            let same = run.iter().chain([at]).map(|same| &chain[*same]).collect::<Vec<_>>();
            between.is_empty() || are_independent(&between, &same)
        });
        match extends {
            Some(run) => run.push(*at),
            None => runs.push(vec![*at]),
        }
        last = Some(*at);
    }
    runs.retain(|run| run.len() > 1);
    runs
}
