//! `statement-flow.mts` and `flow/walk.mts`: walks the statements of one function body and gives every condition
//! check with the facts known to hold there.
pub mod exits;
pub mod known;
pub mod sites;
pub mod switch;

use super::facts::Fact;
use super::scan::{Scan, pattern_names};
use crate::typescript::rules::support::view::Node;
use exits::{exit_of, statements_of};
use std::collections::HashSet;
use switch::LabelCheck;

pub enum Check<'s> {
    /// An `if` or loop test.
    Condition(Node<'s>, Vec<Fact>),
    /// A statement's own expression, whose conditions are found inside it.
    Expression(Node<'s>, Vec<Fact>),
    Label(LabelCheck<'s>),
}

struct Task<'s> {
    statements: Vec<Node<'s>>,
    facts: Vec<Fact>,
}

struct Step<'s> {
    checks: Vec<Check<'s>>,
    children: Vec<Task<'s>>,
    after: Vec<Fact>,
}

fn is_loop(node: Node) -> bool {
    matches!(
        node.kind(),
        "WhileStatement" | "DoWhileStatement" | "ForStatement" | "ForInStatement" | "ForOfStatement"
    )
}

fn own_expressions(node: Node) -> Vec<Node> {
    match node.kind() {
        "ExpressionStatement" => node.node("expression").into_iter().collect(),
        "ReturnStatement" | "ThrowStatement" => node.node("argument").into_iter().collect(),
        "VariableDeclaration" => node
            .nodes("declarations")
            .into_iter()
            .filter_map(|declarator| declarator.node("init"))
            .collect(),
        _ => Vec::new(),
    }
}

fn declared_names(statements: &[Node]) -> HashSet<String> {
    let mut names = HashSet::new();
    for statement in statements {
        match statement.kind() {
            "VariableDeclaration" => names.extend(
                statement
                    .nodes("declarations")
                    .into_iter()
                    .filter_map(|declarator| declarator.node("id"))
                    .flat_map(pattern_names),
            ),
            "FunctionDeclaration" | "ClassDeclaration" => {
                names.extend(statement.node("id").map(pattern_names).unwrap_or_default())
            }
            _ => {}
        }
    }
    names
}

fn nested_lists(node: Node) -> Vec<Vec<Node>> {
    match node.kind() {
        "BlockStatement" => vec![node.nodes("body")],
        "LabeledStatement" => vec![statements_of(node.node("body"))],
        "SwitchStatement" => node
            .nodes("cases")
            .into_iter()
            .map(|case| case.nodes("consequent"))
            .collect(),
        "TryStatement" => {
            let block = node.node("block").map(|block| block.nodes("body")).unwrap_or_default();
            let handler = node
                .node("handler")
                .and_then(|handler| handler.node("body"))
                .map(|body| body.nodes("body"))
                .unwrap_or_default();
            let finalizer = node
                .node("finalizer")
                .map(|block| block.nodes("body"))
                .unwrap_or_default();
            vec![block, handler, finalizer]
        }
        _ => Vec::new(),
    }
}

fn joined(first: &[Fact], second: Vec<Fact>) -> Vec<Fact> {
    let mut all = first.to_vec();
    all.extend(second);
    all
}

impl<'s> Scan<'s, '_> {
    fn guard_fact(&self, test: Node<'s>, holds: bool, exit: Option<&str>) -> Fact {
        let (text, line) = (self.text(test), self.line(test));
        let reason = match exit {
            None => format!(
                "it is inside the {}`if ({text})` on line {line}",
                if holds { "" } else { "`else` of the " }
            ),
            Some(exit) => format!(
                "line {line} {exit} when `{text}` is {}",
                if holds { "false" } else { "true" }
            ),
        };
        self.fact(test, holds, Some(reason))
    }

    fn guard_facts(&self, node: Node<'s>, holds: bool, exit: Option<&str>, branch: Option<Node<'s>>) -> Vec<Fact> {
        let Some(test) = node.node("test") else {
            return Vec::new();
        };
        let known = self.guard_fact(test, holds, exit);
        let after_test = self.after_effects(&[known], &self.effects_of(&[Some(test)]));
        self.after_effects(&after_test, &self.effects_of(&[branch]))
    }

    fn after_if(&self, node: Node<'s>, at_test: &[Fact]) -> Vec<Fact> {
        let (consequent, alternate) = (node.node("consequent"), node.node("alternate"));
        let consequent_exit = exit_of(consequent);
        let alternate_exit = alternate.and_then(|alternate| exit_of(Some(alternate)));
        let consequent_effects = self.effects_of(&[consequent]);
        let alternate_effects = self.effects_of(&[alternate]);
        if let Some(exit) = consequent_exit
            && alternate_exit.is_none()
        {
            return joined(
                &self.after_effects(at_test, &alternate_effects),
                self.guard_facts(node, false, Some(exit), alternate),
            );
        }
        if let Some(exit) = alternate_exit
            && consequent_exit.is_none()
        {
            return joined(
                &self.after_effects(at_test, &consequent_effects),
                self.guard_facts(node, true, Some(exit), consequent),
            );
        }
        if consequent_exit.is_none() {
            self.after_effects(&self.after_effects(at_test, &consequent_effects), &alternate_effects)
        } else {
            Vec::new()
        }
    }

    fn if_flow(&self, node: Node<'s>, facts: &[Fact]) -> Step<'s> {
        let test = node.node("test");
        let at_test = self.after_effects(facts, &self.effects_of(&[test]));
        let children = vec![
            Task {
                statements: statements_of(node.node("consequent")),
                facts: joined(&at_test, self.guard_facts(node, true, None, None)),
            },
            Task {
                statements: statements_of(node.node("alternate")),
                facts: joined(&at_test, self.guard_facts(node, false, None, None)),
            },
        ];
        let after = self.after_if(node, &at_test);
        Step {
            checks: test
                .map(|test| Check::Condition(test, at_test.clone()))
                .into_iter()
                .collect(),
            children,
            after,
        }
    }

    fn loop_flow(&self, node: Node<'s>, facts: &[Fact]) -> Step<'s> {
        let in_loop = self.after_effects(facts, &self.effects_of(&[Some(node)]));
        let guard_test = if node.is("WhileStatement") || node.is("ForStatement") {
            node.node("test")
        } else {
            None
        };
        let entry = match guard_test {
            None => in_loop.clone(),
            Some(test) => {
                let reason = format!(
                    "the loop on line {} only runs while `{}`",
                    self.line(node),
                    self.text(test)
                );
                let known = self.fact(test, true, Some(reason));
                joined(&in_loop, self.after_effects(&[known], &self.effects_of(&[Some(test)])))
            }
        };
        let test = if node.is("DoWhileStatement") {
            node.node("test")
        } else {
            guard_test
        };
        Step {
            checks: test
                .map(|test| Check::Condition(test, in_loop.clone()))
                .into_iter()
                .collect(),
            children: vec![Task {
                statements: statements_of(node.node("body")),
                facts: entry,
            }],
            after: in_loop,
        }
    }

    fn other_flow(&self, node: Node<'s>, facts: &[Fact]) -> Step<'s> {
        let after = if node.is("FunctionDeclaration") {
            facts.to_vec()
        } else {
            self.after_effects(facts, &self.effects_of(&[Some(node)]))
        };
        let own = own_expressions(node);
        self.record_captures(&own, facts);
        let mut checks: Vec<Check> = own
            .iter()
            .map(|expression| Check::Expression(*expression, after.clone()))
            .collect();
        let entry = if node.is("BlockStatement") || node.is("LabeledStatement") {
            facts.to_vec()
        } else {
            after.clone()
        };
        let cases = if node.is("SwitchStatement") {
            self.switch_flow(node, &after)
        } else {
            None
        };
        let children = match cases {
            Some((arms, labels)) => {
                checks.extend(labels.into_iter().map(Check::Label));
                arms.into_iter()
                    .map(|arm| Task {
                        statements: arm.statements,
                        facts: arm.facts,
                    })
                    .collect()
            }
            None => nested_lists(node)
                .into_iter()
                .map(|statements| Task {
                    statements,
                    facts: entry.clone(),
                })
                .collect(),
        };
        let mut after = after;
        after.extend(self.assigned_facts(node));
        after.extend(self.assertion_facts(node));
        Step {
            checks,
            children,
            after,
        }
    }

    /// `conditionChecks`: every condition check of one body with the facts known to hold there.
    pub fn condition_checks(&self, body: Vec<Node<'s>>) -> Vec<Check<'s>> {
        let mut pending = vec![Task {
            statements: body,
            facts: Vec::new(),
        }];
        let mut checks = Vec::new();
        let mut at = 0;
        while at < pending.len() {
            let task = std::mem::replace(
                &mut pending[at],
                Task {
                    statements: Vec::new(),
                    facts: Vec::new(),
                },
            );
            at += 1;
            let shadowed = declared_names(&task.statements);
            let mut facts: Vec<Fact> = task
                .facts
                .into_iter()
                .filter(|known| !known.names.iter().any(|name| shadowed.contains(name)))
                .collect();
            for statement in task.statements {
                let next = if statement.is("IfStatement") {
                    self.if_flow(statement, &facts)
                } else if is_loop(statement) {
                    self.loop_flow(statement, &facts)
                } else {
                    self.other_flow(statement, &facts)
                };
                checks.extend(next.checks);
                pending.extend(next.children.into_iter().filter(|child| !child.statements.is_empty()));
                facts = next.after;
            }
        }
        checks
    }
}
