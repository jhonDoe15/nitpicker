mod methods;
mod writes;

use super::{Lower, base, children};
use crate::context::state::facts::{Body, Step};
use crate::context::state::facts::{Open, Value};
use methods::{FAILING, short_circuit};
pub(super) use methods::{MUTATING, READ_ONLY_MACROS, READING};
use std::collections::HashMap;
use tree_sitter::Node;

impl Lower<'_> {
    fn literal(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let written = base(self.text(name));
        let own = written == self.owner || (written == "Self" && self.implementing());
        let listed = node.child_by_field_name("body").map_or_default(children);
        let mut given = Vec::new();
        let mut rest = false;
        for item in &listed {
            let (field, value) = match item.kind() {
                "field_initializer" => (item.child_by_field_name("field"), item.child_by_field_name("value")),
                "shorthand_field_initializer" => (item.named_child(0), item.named_child(0)),
                _ => {
                    rest = true;
                    item.named_child(0)
                        .into_iter()
                        .for_each(|base| self.expression(base, out));
                    continue;
                }
            };
            if let Some(value) = value {
                self.expression(value, out);
            }
            if let (Some(field), Some(value)) = (field, value) {
                given.push((self.text(field).to_string(), self.value(value), *item));
            }
        }
        if !own {
            return;
        }
        self.accounted.insert(node.id());
        if rest {
            for field in self.fields.clone() {
                if !given.iter().any(|(name, _, _)| *name == field) {
                    given.push((field, Value::Default, node));
                }
            }
        }
        for (field, value, at) in given {
            self.write(at, field, value, false, out);
        }
    }

    fn invoked(&mut self, node: Node, out: &mut Vec<Step>) {
        let name = node.child_by_field_name("macro").map_or("", |it| self.text(it));
        let tokens: String = self.text(node).split_whitespace().collect();
        for field in self.fields.clone() {
            let place = format!("self.{field}");
            if !self.implementing() || !tokens.contains(&place) {
                continue;
            }
            if tokens.contains(&format!("&mut{place}")) || tokens.contains(&format!("{place}=")) {
                self.opened.insert(field.clone(), Open::Borrowed);
            }
            out.push(Step::Read(field.clone()));
            let formatting = READ_ONLY_MACROS.contains(&name.rsplit("::").next().unwrap_or(name));
            if !formatting {
                self.opened.insert(field.clone(), Open::Unrecognised);
            }
            if name.starts_with("write") && tokens.contains(&format!("!({place},")) {
                let value = Value::Changed { by: format!("{name}!") };
                self.write(node, field, value, false, out);
            }
        }
        if FAILING.contains(&name) {
            out.push(Step::Throw);
        }
    }

    pub(super) fn expression(&mut self, node: Node, out: &mut Vec<Step>) {
        match node.kind() {
            "field_expression" => {
                if let Some((field, object)) = self.field_of(node)
                    && self.on_self(object)
                {
                    out.push(Step::Read(field));
                    return;
                }
                node.child_by_field_name("value")
                    .into_iter()
                    .for_each(|it| self.expression(it, out));
            }
            "assignment_expression" | "compound_assignment_expr" => self.assign(node, out),
            "call_expression" => self.call(node, out),
            "binary_expression" if short_circuit(node.child_by_field_name("operator").map(|it| self.text(it))) => {
                node.child_by_field_name("left")
                    .into_iter()
                    .for_each(|it| self.expression(it, out));
                let right = node.child_by_field_name("right");
                let skipped = self.arm(right, false);
                out.push(Step::Branch(skipped, Vec::new()));
            }
            "struct_expression" => self.literal(node, out),
            "macro_invocation" => self.invoked(node, out),
            "reference_expression" => {
                let value = node.child_by_field_name("value");
                let mutable = children(node).iter().any(|it| it.kind() == "mutable_specifier");
                let lent = value
                    .and_then(|it| Some((it.id(), self.field_of(it)?)))
                    .filter(|_| mutable);
                if let Some((id, (field, object))) = lent {
                    if self.elsewhere(object) {
                        self.accounted.insert(id);
                    } else {
                        self.opened.insert(field, Open::Borrowed);
                    }
                }
                if let Some(it) = value {
                    self.expression(it, out);
                }
            }
            "let_declaration" => {
                let value = node.child_by_field_name("value");
                if let Some(it) = value {
                    self.expression(it, out);
                }
                let kind = node.child_by_field_name("type").map(|it| self.text(it).to_string());
                let made = value.and_then(|it| match it.kind() {
                    "struct_expression" => it.child_by_field_name("name").map(|name| self.text(name).to_string()),
                    _ => None,
                });
                if let Some(pattern) = node.child_by_field_name("pattern") {
                    match pattern.kind() {
                        "identifier" => self.declare(self.text(pattern), kind.or(made)),
                        _ => self.pattern(pattern),
                    }
                }
                if let Some(otherwise) = node.child_by_field_name("alternative") {
                    let mut steps = Vec::new();
                    self.expression(otherwise, &mut steps);
                    out.push(Step::Branch(steps, Vec::new()));
                }
            }
            "block" => {
                self.scopes.push(HashMap::new());
                for child in children(node) {
                    self.expression(child, out);
                }
                self.scopes.pop();
            }
            "let_condition" => {
                node.child_by_field_name("value")
                    .into_iter()
                    .for_each(|it| self.expression(it, out));
                node.child_by_field_name("pattern")
                    .into_iter()
                    .for_each(|it| self.pattern(it));
            }
            "if_expression" => self.conditional(node, false, out),
            "match_expression" => self.matched(node, false, out),
            "while_expression" | "loop_expression" | "for_expression" => {
                self.scopes.push(HashMap::new());
                let mut steps = Vec::new();
                node.child_by_field_name("value")
                    .into_iter()
                    .for_each(|it| self.expression(it, out));
                node.child_by_field_name("pattern")
                    .into_iter()
                    .for_each(|it| self.pattern(it));
                for part in ["condition", "body"] {
                    node.child_by_field_name(part)
                        .into_iter()
                        .for_each(|it| self.expression(it, &mut steps));
                }
                self.scopes.pop();
                out.push(Step::Loop(steps));
            }
            "return_expression" => {
                let value = node.named_child(0);
                if let Some(it) = value {
                    self.expression(it, out);
                }
                let failed = value.is_some_and(|it| self.text(it).starts_with("Err("));
                out.push(if failed { Step::Throw } else { Step::Return });
            }
            "break_expression" => out.push(Step::Break),
            "continue_expression" => out.push(Step::Continue),
            "try_expression" => {
                node.named_child(0).into_iter().for_each(|it| self.expression(it, out));
                out.push(Step::Branch(vec![Step::Throw], Vec::new()));
            }
            "await_expression" => {
                node.named_child(0).into_iter().for_each(|it| self.expression(it, out));
                out.push(Step::Suspend);
            }
            "closure_expression" => {
                let name = format!("{}$closure@{}", self.method, self.file.line(node));
                self.scopes.push(HashMap::new());
                node.child_by_field_name("parameters")
                    .into_iter()
                    .for_each(|it| self.pattern(it));
                let steps = self.arm(node.child_by_field_name("body"), false);
                self.scopes.pop();
                let line = self.file.line(node);
                self.deferred.push(Body {
                    name,
                    line,
                    deferred: true,
                    steps,
                    ..Body::default()
                });
            }
            "function_item" | "struct_item" | "impl_item" => {}
            _ => children(node).into_iter().for_each(|child| self.expression(child, out)),
        }
    }
}
