//! The order of the violations, and which of them say the same.
use super::Violation;
use super::links::Step;
use super::validate::severity_order;
use crate::engine::collation::locale_compare;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

fn by_text<'t>(left: impl Iterator<Item = &'t str>, right: impl Iterator<Item = &'t str>) -> Ordering {
    let (mut left, mut right) = (left, right);
    loop {
        match (left.next(), right.next()) {
            (Some(left), Some(right)) => match locale_compare(left, right) {
                Ordering::Equal => {}
                order => return order,
            },
            (left, right) => return left.is_some().cmp(&right.is_some()),
        }
    }
}

fn names<'v>(steps: &'v Option<Vec<Step>>) -> impl Iterator<Item = &'v str> {
    steps.iter().flatten().map(|step| step.name)
}

fn kinds<'v>(violation: &'v Violation) -> impl Iterator<Item = &'v str> {
    violation.dependency_types.iter().copied().flatten().map(AsRef::as_ref)
}

fn order(left: &Violation, right: &Violation) -> Ordering {
    severity_order(left.rule.severity)
        .cmp(&severity_order(right.rule.severity))
        .then_with(|| locale_compare(left.rule.name, right.rule.name))
        .then_with(|| locale_compare(left.from, right.from))
        .then_with(|| locale_compare(left.to, right.to))
        .then_with(|| {
            let (left, right) = (left.unresolved_to, right.unresolved_to);
            locale_compare(left.unwrap_or_default(), right.unwrap_or_default())
        })
        .then_with(|| locale_compare(left.kind, right.kind))
        .then_with(|| by_text(kinds(left), kinds(right)))
        .then_with(|| by_text(names(&left.cycle), names(&right.cycle)))
        .then_with(|| by_text(names(&left.via), names(&right.via)))
}

/// Whether every step of one is a step of the other, which is as long.
fn same_steps(left: &[Step], right: &[Step]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .all(|step| right.iter().any(|other| other.name == step.name))
}

/// Two violations of rules of one name say the same when their cycles have the same steps, or when they are about the
/// same two files and, where both name a way from one to the other, about the same way.
fn is_same(left: &Violation, right: &Violation) -> bool {
    if let (Some(left), Some(right)) = (&left.cycle, &right.cycle) {
        return same_steps(left, right);
    }
    let ways = match (&left.via, &right.via) {
        (Some(left), Some(right)) => same_steps(left, right),
        _ => true,
    };
    ways && left.from == right.from && left.to == right.to
}

/// The violations in order, each said once: of those that say the same, the first.
pub fn reported(mut violations: Vec<Violation>) -> Vec<Violation> {
    violations.sort_by(order);
    let mut reported: Vec<Violation> = Vec::new();
    let mut plain: HashSet<(&str, &str, &str)> = HashSet::new();
    let mut with_steps: HashMap<&str, Vec<usize>> = HashMap::new();
    for violation in violations {
        let name = violation.rule.name;
        let key = (name, violation.from, violation.to);
        let has_steps = violation.cycle.is_some() || violation.via.is_some();
        let alike = with_steps.get(name).into_iter().flatten();
        if plain.contains(&key) || alike.into_iter().any(|index| is_same(&violation, &reported[*index])) {
            continue;
        }
        if has_steps {
            with_steps.entry(name).or_default().push(reported.len());
        } else {
            plain.insert(key);
        }
        reported.push(violation);
    }
    reported
}
