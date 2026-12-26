use super::super::scope::{File, Scope};
use crate::rust::rules::support::{LOOPS, callee, receiver};
use std::collections::HashMap;

const FILLS: &[&str] = &["push", "insert", "push_back", "push_str"];
const EMPTIES: &[&str] = &["clear", "take", "drain", "pop", "remove", "truncate", "retain"];

pub struct Known<'a, 'f> {
    file: &'a File<'f>,
    set: HashMap<u32, usize>,
}

fn binding(file: &File, node: u32) -> Option<u32> {
    file.bindings.resolve(node).map(|binding| binding.node)
}

fn filled(file: &File, statement: u32) -> Option<u32> {
    let view = &file.view;
    let inner = view
        .children(statement)
        .first()
        .copied()
        .filter(|_| view.kind(statement) == "expression_statement")?;
    match view.kind(inner) {
        "assignment_expression" => {
            let value = view.field(inner, "right").map_or("", |value| view.text(value));
            let is_set = value == "true" || value.starts_with("Some(");
            view.field(inner, "left")
                .filter(|_| is_set)
                .and_then(|left| binding(file, left))
        }
        "compound_assignment_expr" if view.marks(inner) == "+=" => {
            view.field(inner, "left").and_then(|left| binding(file, left))
        }
        "call_expression" if callee(view, inner).is_some_and(|name| FILLS.contains(&name)) => {
            receiver(view, inner).and_then(|on| binding(file, on))
        }
        _ => None,
    }
}

fn all_filled(file: &File, statement: u32) -> Vec<u32> {
    let view = &file.view;
    let inner = view
        .children(statement)
        .first()
        .copied()
        .filter(|_| view.kind(statement) == "expression_statement");
    let around = inner.unwrap_or(statement);
    if !LOOPS.contains(&view.kind(around)) {
        return filled(file, statement).into_iter().collect();
    }
    let body = view.field(around, "body").map_or_default(|body| view.children(body));
    body.iter().flat_map(|one| all_filled(file, *one)).collect()
}

fn is_emptied(file: &File, name: u32) -> bool {
    let view = &file.view;
    file.reads_of(name).iter().any(|read| {
        let Some(outer) = view.parent(*read) else { return false };
        let is_reset = view.kind(outer) == "assignment_expression" && file.is_field(*read, "left") && {
            let value = view.field(outer, "right").map_or("", |value| view.text(value));
            value != "true" && !value.starts_with("Some(")
        };
        let call = view.parent(outer).filter(|call| receiver(view, *call) == Some(*read));
        is_reset
            || call
                .and_then(|call| callee(view, call))
                .is_some_and(|name| EMPTIES.contains(&name))
    })
}

impl<'a, 'f> Known<'a, 'f> {
    pub fn on_the_way(file: &'a File<'f>, scope: &Scope, call: u32, goes_on: bool) -> Known<'a, 'f> {
        let view = &file.view;
        let mut set = HashMap::new();
        let mut at = call;
        while let Some(outer) = view.parent(at).filter(|_| at != scope.end) {
            let beside = if view.kind(outer) == "block" {
                view.children(outer)
            } else {
                &[]
            };
            let run = |one: &u32| *one != at && (goes_on || file.start(*one) < file.start(call));
            let filled = beside
                .iter()
                .filter(|one| run(one))
                .flat_map(|one| all_filled(file, *one).into_iter().map(|name| (name, file.start(*one))));
            for (name, start) in filled.filter(|(name, _)| !is_emptied(file, *name)) {
                set.entry(name).or_insert(start);
            }
            at = outer;
        }
        Known { file, set }
    }

    fn is_set(&self, node: u32, at: u32) -> bool {
        let name = binding(self.file, node);
        name.and_then(|name| self.set.get(&name))
            .is_some_and(|start| *start < self.file.start(at))
    }

    pub fn holds(&self, condition: u32) -> bool {
        let view = &self.file.view;
        if self.set.is_empty() {
            return false;
        }
        let is_on = |node: u32, name: &str| {
            callee(view, node) == Some(name) && receiver(view, node).is_some_and(|on| self.is_set(on, condition))
        };
        let first = || view.children(condition).first().copied();
        match view.kind(condition) {
            "let_condition" => {
                let is_some = view
                    .field(condition, "pattern")
                    .is_some_and(|one| view.text(one).starts_with("Some("));
                let value = view.field(condition, "value");
                let bare = value.map(|value| match view.kind(value) {
                    "reference_expression" => view.children(value).last().copied().unwrap_or(value),
                    "call_expression" => receiver(view, value).unwrap_or(value),
                    _ => value,
                });
                is_some && bare.is_some_and(|bare| self.is_set(bare, condition))
            }
            "identifier" => self.is_set(condition, condition),
            "call_expression" => is_on(condition, "is_some"),
            "unary_expression" => view.marks(condition) == "!" && first().is_some_and(|on| is_on(on, "is_empty")),
            "binary_expression" => {
                let is_zero = view
                    .field(condition, "right")
                    .is_some_and(|right| view.text(right) == "0");
                let is_more = matches!(view.marks(condition), ">" | "!=");
                is_zero
                    && is_more
                    && view
                        .field(condition, "left")
                        .is_some_and(|left| self.is_set(left, condition))
            }
            _ => false,
        }
    }
}
