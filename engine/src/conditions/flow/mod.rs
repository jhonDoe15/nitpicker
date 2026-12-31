//! Follows a function statement by statement: which conditions are tested where, and what is known there.
pub mod arms;
pub mod loops;
pub mod names;
pub mod nested;
pub mod sites;
pub mod values;

use super::facts::effects::EffectTable;
use super::facts::opaque::References;
use super::facts::terms::TermScope;
use super::facts::{Fact, Facts, fact, joined};
use super::node::{Names, Node, NodeMap, Tree};
use super::reading::types::Types;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

/// What a unit says about its names and about how its language compares values.
pub struct Scope {
    pub integers: Names,
    pub loose_booleans: bool,
    pub unbounded: bool,
    pub kotlin: bool,
    /// Whether `==` may compare references.
    pub references: bool,
    pub shadowed: Names,
    pub types: Types,
    pub enums: HashSet<String>,
}

impl Scope {
    pub fn terms(&self) -> TermScope<'_> {
        TermScope {
            integers: Some(&self.integers),
            loose_booleans: self.loose_booleans,
            unbounded: self.unbounded,
            references: self.references.then_some(References {
                types: &self.types,
                kotlin: self.kotlin,
            }),
        }
    }
}

pub struct Flow {
    pub scope: Scope,
    /// The names that a call may change.
    pub mutable: Names,
    /// The names that keep their one value.
    pub stable: Names,
    pub effects: RefCell<EffectTable>,
    pub seen: RefCell<NodeMap<()>>,
}

impl Flow {
    pub fn fact(&self, node: &Tree, holds: bool, reason: impl FnOnce() -> String) -> Option<Rc<Fact>> {
        fact(node, &self.scope.terms(), holds, reason)
    }

    /// The facts that still hold after the nodes ran.
    pub fn after<'n>(&self, facts: &Facts, ran: impl IntoIterator<Item = &'n Tree>) -> Facts {
        if facts.is_empty() {
            return facts.clone();
        }
        self.effects.borrow_mut().of(ran).after(facts, &self.mutable)
    }
}

/// Statements to follow, with what is known before the first of them.
pub struct Run {
    pub statements: Vec<Tree>,
    pub facts: Facts,
}

pub enum Tested {
    Condition(Tree),
    /// A statement whose expressions hold the conditions.
    Expression(Tree),
}

pub struct Check {
    pub tested: Tested,
    pub facts: Facts,
}

/// What a statement leads to: conditions to check, statements inside it, and what is known after it.
struct Step {
    checks: Vec<Check>,
    runs: Vec<Run>,
    after: Facts,
}

pub fn statements_of(node: Option<&Tree>) -> Vec<Tree> {
    match node {
        None => Vec::new(),
        Some(node) if node.is("none") => Vec::new(),
        Some(node) if node.is("block") => node.children.clone(),
        Some(node) => vec![node.clone()],
    }
}

fn last_statement(node: &Tree) -> Option<&Tree> {
    if node.is("block") {
        return node.children.last();
    }
    (!node.is("none")).then_some(node)
}

fn leaves(node: Option<&Tree>) -> bool {
    let Some(last) = node.and_then(last_statement) else {
        return false;
    };
    if last.is("if") && !last.child(2).is("none") {
        return leaves(last.children.get(1)) && leaves(last.children.get(2));
    }
    matches!(last.kind, "return" | "throw" | "break" | "continue")
}

/// How the statements always end, when they never run on into what follows.
pub fn exit_of(node: Option<&Tree>) -> Option<&'static str> {
    if !leaves(node) {
        return None;
    }
    Some(match node.and_then(last_statement)?.kind {
        "return" => "returns",
        "throw" => "throws",
        "break" => "breaks",
        "continue" => "continues",
        _ => "leaves",
    })
}

/// What an `if` says about its test in a branch, or after it when the other branch leaves.
fn guard(node: &Tree, flow: &Flow, holds: bool, left: Option<(&'static str, Option<&Tree>)>) -> Vec<Rc<Fact>> {
    let test = node.first();
    let reason = || {
        let (line, text) = (test.line(), test.shown());
        match left {
            Some((exit, _)) => format!("line {line} {exit} when `{text}` is {}", !holds),
            None => {
                let place = if holds { "" } else { "`else` of the " };
                format!("it is inside the {place}`if ({text})` on line {line}")
            }
        }
    };
    let known: Facts = Rc::new(flow.fact(test, holds, reason).into_iter().collect());
    let ran = left.and_then(|(_, branch)| branch);
    flow.after(&flow.after(&known, [test]), ran).to_vec()
}

fn after_if(node: &Tree, at_test: &Facts, flow: &Flow) -> Facts {
    let (then, otherwise) = (node.children.get(1), node.child(2));
    let then_exit = exit_of(then);
    let other_exit = (!otherwise.is("none")).then(|| exit_of(Some(otherwise))).flatten();
    match (then_exit, other_exit) {
        (Some(exit), None) => joined(
            &flow.after(at_test, [otherwise]),
            guard(node, flow, false, Some((exit, Some(otherwise)))),
        ),
        (None, Some(exit)) => joined(&flow.after(at_test, then), guard(node, flow, true, Some((exit, then)))),
        (None, None) => flow.after(&flow.after(at_test, then), [otherwise]),
        (Some(_), Some(_)) => Facts::default(),
    }
}

fn if_step(node: &Tree, facts: &Facts, flow: &Flow) -> Step {
    let test = node.first();
    let at_test = flow.after(facts, [test]);
    let run = |branch: usize, holds: bool| Run {
        statements: statements_of(node.children.get(branch)),
        facts: joined(&at_test, guard(node, flow, holds, None)),
    };
    Step {
        checks: vec![Check {
            tested: Tested::Condition(test.clone()),
            facts: at_test.clone(),
        }],
        runs: vec![run(1, true), run(2, false)],
        after: after_if(node, &at_test, flow),
    }
}

fn loop_step(node: &Tree, facts: &Facts, flow: &Flow) -> Step {
    let inside = flow.after(facts, [node]);
    let body = if node.is("do") {
        node.children.first()
    } else {
        node.children.last()
    };
    let entry = loops::entry(node, flow);
    Step {
        checks: entry
            .test
            .map(|test| Check {
                tested: Tested::Condition(test.clone()),
                facts: inside.clone(),
            })
            .into_iter()
            .collect(),
        runs: vec![Run {
            statements: statements_of(body),
            facts: joined(&inside, entry.facts.iter().cloned()),
        }],
        after: inside,
    }
}

fn other_step(node: &Tree, facts: &Facts, flow: &Flow) -> Step {
    let after = flow.after(facts, [node]);
    if node.is("block") {
        return Step {
            checks: Vec::new(),
            runs: vec![Run {
                statements: node.children.clone(),
                facts: facts.clone(),
            }],
            after,
        };
    }
    let mut checks = vec![Check {
        tested: Tested::Expression(node.clone()),
        facts: after.clone(),
    }];
    let nested = nested::within(node, facts, &after, flow);
    checks.extend(nested.checks);
    Step {
        checks,
        runs: nested.runs,
        after: joined(&after, values::statement_facts(node, flow)),
    }
}

/// The facts about names that the statements do not declare anew.
fn unshadowed(facts: &Facts, statements: &[Tree]) -> Facts {
    let declared = |fact: &Rc<Fact>| {
        statements
            .iter()
            .filter(|statement| statement.is("declare"))
            .filter_map(|statement| statement.children.get(1)?.value.as_ref())
            .any(|name| fact.names.contains(name))
    };
    if facts.iter().any(declared) {
        return Rc::new(facts.iter().filter(|fact| !declared(fact)).cloned().collect());
    }
    facts.clone()
}

/// The conditions that running the statements tests, with what is known at each.
pub fn checks_of(statements: Vec<Tree>, flow: &Flow) -> Vec<Check> {
    let mut checks = Vec::new();
    let mut pending = std::collections::VecDeque::from([Run {
        statements,
        facts: Facts::default(),
    }]);
    while let Some(run) = pending.pop_front() {
        let mut facts = unshadowed(&run.facts, &run.statements);
        for statement in &run.statements {
            let step = match statement.kind {
                "if" => if_step(statement, &facts, flow),
                "for" | "foreach" | "while" | "do" => loop_step(statement, &facts, flow),
                _ => other_step(statement, &facts, flow),
            };
            checks.extend(step.checks);
            pending.extend(step.runs.into_iter().filter(|run| !run.statements.is_empty()));
            facts = step.after;
        }
    }
    checks
}

/// A node that stands for one that the source does not hold, such as an expression body as a statement.
pub fn evaluated(value: &Tree) -> Tree {
    Tree::new(Node {
        kind: "evaluate",
        children: vec![value.clone()],
        start: value.start,
        end: value.end,
        ..Node::default()
    })
}
