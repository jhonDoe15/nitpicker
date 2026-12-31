//! The statements inside an expression or another statement: blocks, lambdas and the arms of a switch.
use super::arms::{arm_flow, is_switch};
use super::names::declared_names;
use super::{Check, Flow, Run, evaluated};
use crate::conditions::facts::Facts;
use crate::conditions::node::{Node, Text, Tree, same};
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Default)]
pub struct Nested {
    pub runs: Vec<Run>,
    pub checks: Vec<Check>,
}

fn is_statement(node: &Node) -> bool {
    matches!(
        node.kind,
        "block"
            | "if"
            | "return"
            | "throw"
            | "break"
            | "continue"
            | "evaluate"
            | "declare"
            | "for"
            | "while"
            | "do"
            | "foreach"
            | "statement"
    )
}

pub fn lambda_statements(lambda: &Node) -> Vec<Tree> {
    let body = lambda.children.iter().find(|part| !part.is("parameters"));
    match body {
        None => Vec::new(),
        Some(body) if body.is("block") => body.children.clone(),
        Some(body) if is_statement(body) => vec![body.clone()],
        Some(body) => vec![evaluated(body)],
    }
}

/// The facts that still hold whenever the lambda runs.
fn carried(facts: &Facts, lambda: &Tree, flow: &Flow) -> Facts {
    if facts.is_empty() {
        return facts.clone();
    }
    let own = declared_names(lambda);
    let holds = |name: &Text| flow.stable.contains(name) && !own.contains(name) && &**name != "it";
    let kept = facts
        .iter()
        .filter(|fact| !fact.reads_members && fact.names.iter().all(holds));
    Rc::new(kept.cloned().collect())
}

pub fn within(node: &Tree, before: &Facts, after: &Facts, flow: &Flow) -> Nested {
    let mut found = Nested::default();
    let mut pending = VecDeque::from([node]);
    while let Some(part) = pending.pop_front() {
        if part.is("block") && !same(part, node) {
            found.runs.push(Run {
                statements: part.children.clone(),
                facts: after.clone(),
            });
        } else if part.is("lambda") {
            flow.seen.borrow_mut().insert(part, ());
            found.runs.push(Run {
                statements: lambda_statements(part),
                facts: carried(before, part, flow),
            });
        } else if is_switch(part) {
            let arms = arm_flow(part, after, flow);
            found.runs.extend(arms.runs);
            found.checks.extend(arms.checks);
            pending.extend(part.children.first());
        } else {
            pending.extend(&part.children);
        }
    }
    found
}
