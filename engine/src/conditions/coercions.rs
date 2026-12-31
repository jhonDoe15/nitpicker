//! The values that a unit turns into `true` or `false` although they already are: `x == true`, `bool(x)`.
use super::facts::effects::is_boolean_conversion;
use super::facts::terms::term_of;
use super::facts::{Fact, Facts, joined};
use super::flow::Flow;
use super::flow::sites::chain_operands;
use super::node::{Node, Tree};
use crate::typescript::rules::logic_terms::{Term, logical};
use std::collections::VecDeque;
use std::rc::Rc;

pub struct Coercion {
    pub node: Tree,
    pub query: Term,
    pub facts: Facts,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Holds,
    Fails,
    Untested,
}

/// How a node is reached from the one that holds it: the siblings that ran before, and what the test among them gave.
struct Step {
    before: Vec<Tree>,
    outcome: Outcome,
    above: Place,
}

type Place = Option<Rc<Step>>;

fn is_reference(node: Option<&Tree>) -> bool {
    node.is_some_and(|node| matches!(node.kind, "name" | "member" | "index"))
}

fn owner_of<'n>(node: Option<&'n Tree>, member: &str) -> Option<&'n Tree> {
    node.filter(|node| node.is("member") && node.value_is(member))?
        .children
        .first()
}

/// `Boolean.TRUE.equals(x)`.
fn is_true_equals(callee: &Tree) -> bool {
    owner_of(owner_of(Some(callee), "equals"), "TRUE").is_some_and(|owner| owner.value_is("Boolean"))
}

fn is_equals_true(node: &Node) -> bool {
    let is_true = |side: Option<&Tree>| side.is_some_and(|side| side.is_literal("boolean") && side.value_is("true"));
    let (left, right) = (node.children.first(), node.children.get(1));
    node.value_is("==") && ((is_reference(left) && is_true(right)) || (is_reference(right) && is_true(left)))
}

fn coerced(node: &Tree, flow: &Flow) -> Option<Term> {
    let scope = flow.scope.terms();
    match (node.kind, &node.children[..]) {
        ("call", [callee, subject]) if is_reference(Some(subject)) => {
            if is_boolean_conversion(callee) {
                return term_of(subject, &scope);
            }
            if !is_true_equals(callee) {
                return None;
            }
            let subject = term_of(subject, &scope)?;
            let null = Term::new("literal", Some("null"), Vec::new());
            let is_there = Term::new("binary", Some("!=="), vec![subject.clone(), null]);
            Some(logical(Some("&&"), vec![is_there, subject]))
        }
        ("binary", _) if is_equals_true(node) => term_of(node, &scope),
        _ => None,
    }
}

fn facts_after(tests: &[Tree], holds: bool, flow: &Flow) -> Facts {
    let mut known = Facts::default();
    for test in tests {
        let reason = || {
            format!(
                "it is only reached when `{}` is {holds}",
                test.or_text("the test before it")
            )
        };
        known = flow.after(&joined(&known, flow.fact(test, holds, reason)), [test]);
    }
    known
}

fn facts_of_test(test: &Tree, holds: bool, flow: &Flow) -> Facts {
    let whole = facts_after(std::slice::from_ref(test), holds, flow);
    let is_joined = test.is("binary") && test.value_is(if holds { "&&" } else { "||" });
    if whole.is_empty() && is_joined {
        return facts_after(&chain_operands(test), holds, flow);
    }
    whole
}

fn facts_at(place: &Place, flow: &Flow) -> Facts {
    let Some(step) = place else {
        return Facts::default();
    };
    let known = flow.after(&facts_at(&step.above, flow), &step.before);
    if step.outcome == Outcome::Untested {
        return known;
    }
    let told: Vec<Rc<Fact>> = step
        .before
        .iter()
        .flat_map(|test| facts_of_test(test, step.outcome == Outcome::Holds, flow).to_vec())
        .collect();
    joined(&known, told)
}

/// The parts of a node, each with how it is reached.
fn parts_of<'n>(node: &'n Tree, place: &Place) -> Vec<(&'n Tree, Place)> {
    let step = |before: &[Tree], outcome: Outcome| {
        Some(Rc::new(Step {
            before: before.to_vec(),
            outcome,
            above: place.clone(),
        }))
    };
    let tested = |outcome: Outcome| step(&node.children[..1], outcome);
    match &node.children[..] {
        [test, then, otherwise] if matches!(node.kind, "conditional" | "if") => {
            if then.is("block") || otherwise.is("block") {
                return Vec::new();
            }
            vec![
                (test, place.clone()),
                (then, tested(Outcome::Holds)),
                (otherwise, tested(Outcome::Fails)),
            ]
        }
        [left, right] if node.is_chain() => {
            let outcome = if node.value_is("&&") {
                Outcome::Holds
            } else {
                Outcome::Fails
            };
            vec![(left, place.clone()), (right, tested(outcome))]
        }
        children => {
            let parts: Vec<&Tree> = children
                .iter()
                .filter(|child| !matches!(child.kind, "block" | "lambda"))
                .collect();
            let before = |at: usize| -> Vec<Tree> { parts[..at].iter().map(|part| Tree::clone(part)).collect() };
            parts
                .iter()
                .enumerate()
                .map(|(at, part)| (*part, step(&before(at), Outcome::Untested)))
                .collect()
        }
    }
}

pub fn coercions_in(root: &Tree, flow: &Flow) -> Vec<Coercion> {
    let mut found = Vec::new();
    let mut pending = VecDeque::from([(root, Place::None)]);
    while let Some((node, place)) = pending.pop_front() {
        if let Some(query) = coerced(node, flow) {
            found.push(Coercion {
                node: node.clone(),
                query,
                facts: facts_at(&place, flow),
            });
        }
        pending.extend(parts_of(node, &place));
    }
    found
}
