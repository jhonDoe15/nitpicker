use super::{Lower, base, children};
use crate::context::state::facts::{Open, Value};
use crate::context::state::facts::{Body, Step};
use std::collections::HashMap;
use tree_sitter::Node;

const MUTATING: &[&str] = &[
    "push", "pop", "insert", "remove", "clear", "take", "replace", "extend", "retain", "truncate", "drain", "append",
    "get_or_insert", "get_or_insert_with", "sort", "sort_by", "sort_by_key", "sort_unstable", "reverse", "dedup",
    "push_back", "push_front", "pop_back", "pop_front", "push_str", "fetch_add", "fetch_sub", "store", "swap", "set",
];
const READING: &[&str] = &[
    "len", "is_empty", "get", "contains", "contains_key", "iter", "clone", "as_ref", "as_str", "as_deref", "is_some",
    "is_none", "first", "last", "starts_with", "ends_with", "to_string", "to_owned", "to_vec", "cmp", "eq", "load",
];
const FAILING: &[&str] = &["panic", "bail", "unreachable", "todo", "unimplemented"];

impl Lower<'_> {
    fn write(&mut self, node: Node, field: String, value: Value, other_instance: bool, out: &mut Vec<Step>) {
        self.written.insert(field.clone());
        out.push(Step::Write { field, line: self.file.line(node), value, other_instance });
    }

    fn receiver(&mut self, field: &str, object: Node) -> Option<bool> {
        if self.on_self(object) {
            return Some(false);
        }
        match self.type_of(object) {
            Some(kind) if kind == self.owner => Some(true),
            Some(_) => None,
            None => {
                self.opened.insert(field.to_string(), Open::UnknownReceiver);
                None
            }
        }
    }

    fn assign(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(left) = node.child_by_field_name("left") else { return };
        let right = node.child_by_field_name("right");
        let plain = node.kind() == "assignment_expression";
        let field = self.field_of(left);
        if field.is_none() {
            self.expression(left, out);
        }
        if let Some((field, _)) = field.as_ref().filter(|_| !plain) {
            out.push(Step::Read(field.clone()));
        }
        right.into_iter().for_each(|right| self.expression(right, out));
        let value = right.filter(|_| plain).map_or(Value::Opaque, |right| self.value(right));
        if self.text(left) == "*self" && self.implementing() {
            if right.is_none_or(|right| right.kind() != "struct_expression") {
                for field in self.fields.clone() {
                    self.write(node, field, Value::Opaque, false, out);
                }
            }
        } else if let Some((field, object)) = field {
            if let Some(other) = self.receiver(&field, object) {
                self.write(node, field, value, other, out);
            }
        }
    }

    fn call(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(function) = node.child_by_field_name("function") else { return };
        let object = function.child_by_field_name("value").filter(|_| function.kind() == "field_expression");
        let name = function.child_by_field_name("field").map(|it| self.text(it));
        match object {
            Some(object) => self.expression(object, out),
            None => self.expression(function, out),
        }
        let arguments = node.child_by_field_name("arguments");
        let count = arguments.map_or(0, |list| children(list).len());
        arguments.into_iter().for_each(|list| self.expression(list, out));
        let own = match (object, name) {
            (Some(object), Some(name)) if self.on_self(object) => Some(format!("{name}/{count}")),
            _ => {
                let written = self.text(function);
                let associated = written.strip_prefix("Self::").filter(|_| self.implementing());
                associated.map(|name| format!("{name}/{count}"))
            }
        };
        out.push(Step::Call { own, may_throw: false });
        let Some((field, holder)) = object.and_then(|object| self.field_of(object)) else { return };
        let Some(name) = name else { return };
        if MUTATING.contains(&name) {
            if let Some(other) = self.receiver(&field, holder) {
                let value = if name == "take" { Value::Null } else { Value::Changed { by: name.to_string() } };
                self.write(node, field, value, other, out);
            }
        } else if !READING.contains(&name) {
            self.shared.insert(field);
        }
    }

    fn literal(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(name) = node.child_by_field_name("name") else { return };
        let written = base(self.text(name));
        let own = written == self.owner || (written == "Self" && self.implementing());
        let listed = node.child_by_field_name("body").map(children).unwrap_or_default();
        let mut given = Vec::new();
        let mut rest = false;
        for item in &listed {
            let (field, value) = match item.kind() {
                "field_initializer" => (item.child_by_field_name("field"), item.child_by_field_name("value")),
                "shorthand_field_initializer" => (item.named_child(0), item.named_child(0)),
                _ => {
                    rest = true;
                    item.named_child(0).into_iter().for_each(|base| self.expression(base, out));
                    continue;
                }
            };
            value.into_iter().for_each(|value| self.expression(value, out));
            if let (Some(field), Some(value)) = (field, value) {
                given.push((self.text(field).to_string(), self.value(value), *item));
            }
        }
        if !own {
            return;
        }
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
                if let Some((field, object)) = self.field_of(node) {
                    if self.on_self(object) {
                        out.push(Step::Read(field));
                        return;
                    }
                }
                node.child_by_field_name("value").into_iter().for_each(|it| self.expression(it, out));
            }
            "assignment_expression" | "compound_assignment_expr" => self.assign(node, out),
            "call_expression" => self.call(node, out),
            "struct_expression" => self.literal(node, out),
            "macro_invocation" => self.invoked(node, out),
            "reference_expression" => {
                let value = node.child_by_field_name("value");
                let mutable = children(node).iter().any(|it| it.kind() == "mutable_specifier");
                if let Some((field, _)) = value.and_then(|it| self.field_of(it)).filter(|_| mutable) {
                    self.opened.insert(field, Open::Borrowed);
                }
                value.into_iter().for_each(|it| self.expression(it, out));
            }
            "let_declaration" => {
                let value = node.child_by_field_name("value");
                value.into_iter().for_each(|it| self.expression(it, out));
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
                children(node).into_iter().for_each(|child| self.expression(child, out));
                self.scopes.pop();
            }
            "let_condition" => {
                node.child_by_field_name("value").into_iter().for_each(|it| self.expression(it, out));
                node.child_by_field_name("pattern").into_iter().for_each(|it| self.pattern(it));
            }
            "if_expression" => self.conditional(node, false, out),
            "match_expression" => self.matched(node, false, out),
            "while_expression" | "loop_expression" | "for_expression" => {
                self.scopes.push(HashMap::new());
                let mut steps = Vec::new();
                node.child_by_field_name("value").into_iter().for_each(|it| self.expression(it, out));
                node.child_by_field_name("pattern").into_iter().for_each(|it| self.pattern(it));
                for part in ["condition", "body"] {
                    node.child_by_field_name(part).into_iter().for_each(|it| self.expression(it, &mut steps));
                }
                self.scopes.pop();
                out.push(Step::Loop(steps));
            }
            "return_expression" => {
                let value = node.named_child(0);
                value.into_iter().for_each(|it| self.expression(it, out));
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
                node.child_by_field_name("parameters").into_iter().for_each(|it| self.pattern(it));
                let steps = self.arm(node.child_by_field_name("body"), false);
                self.scopes.pop();
                let line = self.file.line(node);
                self.deferred.push(Body { name, line, deferred: true, steps, ..Body::default() });
            }
            "function_item" | "struct_item" | "impl_item" => {}
            _ => children(node).into_iter().for_each(|child| self.expression(child, out)),
        }
    }
}
