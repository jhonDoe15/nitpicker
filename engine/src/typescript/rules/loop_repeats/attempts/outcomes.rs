//! `attempt-outcomes.mts`: what a test on the answer of an attempt says: it worked, it failed, or nothing came back.
use crate::typescript::rules::loop_repeats::names::{callee_name, descendants, is_function, name_of};
use crate::typescript::rules::loop_repeats::paging::is_reference;
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

static ERROR: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?:^e|E)rr(?:ors?)?(?:[^a-z]|$)|^ex?$|[Ff]ail").unwrap());

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome {
    Success,
    Failure,
    Absent,
}

pub struct Attempt<'v> {
    pub call: Node<'v>,
    pub names: HashSet<String>,
}

/// `readsError`: the name, or a field read from it, is one for an error.
pub fn reads_error(read: Node) -> bool {
    let mut links = std::iter::successors(Some(read), |node| {
        node.parent()
            .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(*node))
    });
    links.any(|link| ERROR.is_match(&callee_name(Some(link))))
}

fn is_empty(view: Node) -> bool {
    if view.is("Identifier") {
        return name_of(Some(view)).as_deref() == Some("undefined");
    }
    view.is("Literal")
        && match view.get("value") {
            Value::Null => view.is_null_value(),
            Value::Bool(value) => !value,
            Value::Number(value) => value == 0.0,
            Value::Text(..) => view.text("value").is_some_and(|text| text.is_empty()),
            _ => false,
        }
}

fn compares_away(comparison: Node, link: Node) -> bool {
    let sides = [comparison.node("left"), comparison.node("right")];
    let Some(other) = sides.into_iter().flatten().find(|side| *side != link) else {
        return false;
    };
    match comparison.text("operator").as_deref() {
        Some("==" | "===") => is_empty(other),
        Some("!=" | "!==") => other.is("Literal") && !is_empty(other),
        _ => false,
    }
}

fn turns_over(link: Node) -> bool {
    link.parent().is_some_and(|parent| {
        (parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("!"))
            || (parent.is("BinaryExpression") && compares_away(parent, link))
    })
}

fn is_negated(read: Node, test: Node) -> bool {
    let links = std::iter::successors(Some(read), |link| link.parent());
    links
        .take_while(|link| *link != test)
        .filter(|link| turns_over(*link))
        .count()
        % 2
        == 1
}

/// `readsOf`: the call itself and the places that read its answer.
pub fn reads_of<'v>(nodes: &[Node<'v>], attempt: &Attempt) -> Vec<Node<'v>> {
    let names =
        |node: Node| is_reference(node) && name_of(Some(node)).is_some_and(|name| attempt.names.contains(&name));
    nodes
        .iter()
        .copied()
        .filter(|node| *node == attempt.call || names(*node))
        .collect()
}

/// `outcomeOf`; `None` for a test that does not read the answer.
pub fn outcome_of(test: Node, attempt: &Attempt) -> Option<Outcome> {
    let reads = reads_of(&descendants(test, is_function), attempt);
    if reads.is_empty() {
        return None;
    }
    let errors: Vec<&Node> = reads.iter().filter(|read| reads_error(**read)).collect();
    if !errors.is_empty() {
        let none = errors.into_iter().all(|read| is_negated(*read, test));
        return Some(if none { Outcome::Success } else { Outcome::Failure });
    }
    Some(if reads.into_iter().all(|read| is_negated(read, test)) {
        Outcome::Absent
    } else {
        Outcome::Success
    })
}
