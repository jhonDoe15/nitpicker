use super::{Lower, children};
use crate::context::state::facts::Step;
use crate::context::state::facts::{Check, Value};
use std::collections::HashMap;
use tree_sitter::Node;

impl Lower<'_> {
    fn branch(&mut self, condition: Node, then: Vec<Step>, otherwise: Vec<Step>, out: &mut Vec<Step>) {
        let mut yes = vec![Step::Assume(self.checks(condition, true))];
        yes.extend(then);
        let mut no = vec![Step::Assume(self.checks(condition, false))];
        no.extend(otherwise);
        out.push(Step::Branch(yes, no));
    }

    pub(super) fn pattern(&mut self, pattern: Node) {
        let mut names = Vec::new();
        crate::engine::source::walk(pattern, |node| {
            if matches!(node.kind(), "identifier" | "shorthand_field_identifier") {
                names.push(self.text(node).to_string());
            }
        });
        for name in &names {
            self.declare(name, None);
        }
    }

    pub(super) fn conditional(&mut self, node: Node, tail: bool, out: &mut Vec<Step>) {
        let Some(condition) = node.child_by_field_name("condition") else {
            return;
        };
        self.scopes.push(HashMap::new());
        self.expression(condition, out);
        let consequence = node.child_by_field_name("consequence");
        let then = self.arm(consequence, tail);
        self.scopes.pop();
        let alternative = node.child_by_field_name("alternative").and_then(|it| it.named_child(0));
        let otherwise = self.arm(alternative, tail);
        self.branch(condition, then, otherwise, out);
    }

    pub(super) fn arm(&mut self, node: Option<Node>, tail: bool) -> Vec<Step> {
        let mut steps = Vec::new();
        if let Some(node) = node {
            if tail {
                self.tail(node, &mut steps);
            } else {
                self.expression(node, &mut steps);
            }
        }
        steps
    }

    pub(super) fn matched(&mut self, node: Node, tail: bool, out: &mut Vec<Step>) {
        let subject = node.child_by_field_name("value");
        if let Some(it) = subject {
            self.expression(it, out);
        }
        let arms = node.child_by_field_name("body").map_or_default(children);
        let mut chain: Option<Vec<Step>> = None;
        for arm in arms.into_iter().rev().filter(|arm| arm.kind() == "match_arm") {
            self.scopes.push(HashMap::new());
            let pattern = arm.child_by_field_name("pattern");
            if let Some(it) = pattern {
                self.pattern(it);
            }
            let mut steps = Vec::new();
            if let (Some(subject), Some(pattern)) = (subject, pattern) {
                let subject = self.value(subject);
                let text = self.text(pattern).to_string();
                if !matches!(subject, Value::Opaque) && text != "_" {
                    let other = Some(Value::Constant { text });
                    let check = Check {
                        subject,
                        operator: "==".into(),
                        other,
                    };
                    steps.push(Step::Assume(vec![check]));
                }
            }
            steps.extend(self.arm(arm.child_by_field_name("value"), tail));
            self.scopes.pop();
            chain = Some(match chain {
                None => steps,
                Some(rest) => vec![Step::Branch(steps, rest)],
            });
        }
        out.extend(chain.into_iter().flatten());
    }

    pub(super) fn tail(&mut self, node: Node, out: &mut Vec<Step>) {
        match node.kind() {
            "block" => {
                self.scopes.push(HashMap::new());
                let listed = children(node);
                for (index, child) in listed.iter().enumerate() {
                    let last = index + 1 == listed.len();
                    if last {
                        self.tail(*child, out);
                    } else {
                        self.expression(*child, out);
                    }
                }
                self.scopes.pop();
            }
            "expression_statement" if !self.text(node).ends_with(';') => {
                node.named_child(0).into_iter().for_each(|child| self.tail(child, out));
            }
            "if_expression" => self.conditional(node, true, out),
            "match_expression" => self.matched(node, true, out),
            "call_expression" if self.text(node).starts_with("Err(") => {
                self.expression(node, out);
                out.push(Step::Throw);
            }
            _ => self.expression(node, out),
        }
    }
}
