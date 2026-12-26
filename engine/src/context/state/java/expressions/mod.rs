pub(super) mod uses;
mod writes;

use super::Lower;
use crate::context::state::facts::{Body, Step};
use crate::engine::source::{SourceFile, named_children, parent, walk};
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) const MUTATING: &[&str] = &[
    "add",
    "addAll",
    "addFirst",
    "addLast",
    "put",
    "putAll",
    "putIfAbsent",
    "remove",
    "removeAll",
    "removeIf",
    "retainAll",
    "clear",
    "offer",
    "push",
    "poll",
    "pop",
    "set",
    "merge",
    "compute",
    "computeIfAbsent",
    "computeIfPresent",
    "replace",
    "replaceAll",
    "sort",
    "increment",
    "decrement",
    "incrementAndGet",
    "getAndIncrement",
    "decrementAndGet",
    "addAndGet",
    "getAndSet",
    "compareAndSet",
];
const HARMLESS: &[&str] = &[
    "size",
    "isEmpty",
    "equals",
    "length",
    "of",
    "emptyList",
    "emptyMap",
    "emptySet",
];
const READING: &[&str] = &[
    "size",
    "isEmpty",
    "length",
    "get",
    "contains",
    "containsKey",
    "containsValue",
    "equals",
    "hashCode",
    "toString",
    "stream",
    "getOrDefault",
    "indexOf",
    "charAt",
    "startsWith",
    "endsWith",
];

fn short_circuit(operator: Option<&str>) -> bool {
    matches!(operator, Some("&&" | "||"))
}

fn simple(kind: &str) -> &str {
    let plain = kind.split('<').next().unwrap_or(kind);
    plain.rsplit('.').next().unwrap_or(plain)
}

fn matched(selector: Node) -> bool {
    let Some(switch) = parent(selector).filter(|holder| holder.kind() == "switch_expression") else {
        return false;
    };
    let mut found = false;
    walk(switch, |node| {
        found |= matches!(node.kind(), "pattern" | "type_pattern" | "record_pattern");
    });
    found
}

pub(super) fn escapes(file: &SourceFile, node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "argument_list" | "return_statement" | "variable_declarator" | "array_initializer" | "array_access" => true,
        "lambda_expression" => holder.child_by_field_name("body") == Some(node),
        "method_reference" | "yield_statement" | "throw_statement" => true,
        "expression_statement" => parent(holder).is_some_and(|rule| rule.kind() == "switch_rule"),
        "instanceof_expression" => {
            holder.child_by_field_name("name").is_some() || holder.child_by_field_name("pattern").is_some()
        }
        "parenthesized_expression" => matched(holder) || escapes(file, holder),
        "cast_expression" | "ternary_expression" => escapes(file, holder),
        "assignment_expression" => holder.child_by_field_name("right") == Some(node),
        "method_invocation" => {
            let name = holder.child_by_field_name("name").map_or("", |it| file.text_of(it));
            let listed = READING.contains(&name) || MUTATING.contains(&name);
            holder.child_by_field_name("object") == Some(node) && !listed
        }
        "field_access" => parent(holder).is_some_and(|outer| {
            outer.kind() == "assignment_expression" && outer.child_by_field_name("left") == Some(holder)
        }),
        _ => false,
    }
}

impl Lower<'_> {
    fn read(&mut self, node: Node, field: String, out: &mut Vec<Step>) {
        if escapes(self.file, node) {
            self.shared.insert(field.clone());
        }
        out.push(Step::Read(field));
    }

    pub(super) fn later(&mut self, node: Node, parameters: Vec<String>, body: impl FnOnce(&mut Self, &mut Vec<Step>)) {
        let name = format!("{}$lambda@{}", self.method, self.file.line(node));
        let outer = std::mem::replace(&mut self.method, name.clone());
        self.scopes
            .push(parameters.into_iter().map(|it| (it, None)).collect::<HashMap<_, _>>());
        let mut steps = Vec::new();
        body(self, &mut steps);
        self.scopes.pop();
        self.method = outer;
        let line = self.file.line(node);
        self.deferred.push(Body {
            name,
            line,
            deferred: true,
            steps,
            ..Body::default()
        });
    }

    fn lambda(&mut self, node: Node) {
        let parameters = node.child_by_field_name("parameters").map_or_else(Vec::new, |list| {
            let named = if list.kind() == "identifier" {
                vec![list]
            } else {
                named_children(list)
            };
            let named = named.into_iter().map(|it| it.child_by_field_name("name").unwrap_or(it));
            named.map(|it| self.text(it).into()).collect()
        });
        let body = node.child_by_field_name("body");
        self.later(node, parameters, |lower, steps| {
            if let Some(body) = body {
                lower.statement(body, steps);
            }
        });
    }

    fn call(&mut self, node: Node, out: &mut Vec<Step>) {
        let object = node.child_by_field_name("object");
        if let Some(object) = object {
            self.expression(object, out);
        }
        let arguments = node.child_by_field_name("arguments");
        if let Some(list) = arguments {
            self.expression(list, out);
        }
        let name = node.child_by_field_name("name").map_or("", |it| self.text(it));
        let arity = arguments.map_or(0, |list| list.named_child_count());
        let parent_call = object.is_some_and(|object| object.kind() == "super");
        let own = if parent_call {
            Some(format!("super.{name}/{arity}"))
        } else {
            self.own_object(object).then(|| format!("{name}/{arity}"))
        };
        let may_throw = own.is_some() || !HARMLESS.contains(&name);
        out.push(Step::Call { own, may_throw });
        if MUTATING.contains(&name) {
            self.mutate(node, object, name, out);
        }
    }

    fn creation(&mut self, node: Node, out: &mut Vec<Step>) {
        let arguments = node.child_by_field_name("arguments");
        if let Some(list) = arguments {
            self.expression(list, out);
        }
        let may_throw = arguments.is_some_and(|list| list.named_child_count() > 0);
        out.push(Step::Call { own: None, may_throw });
        for body in named_children(node)
            .into_iter()
            .filter(|child| child.kind() == "class_body")
        {
            for method in named_children(body)
                .into_iter()
                .filter(|child| child.kind() == "method_declaration")
            {
                let block = method.child_by_field_name("body");
                self.later(method, Vec::new(), |lower, steps| {
                    lower.parameters(method);
                    if let Some(block) = block {
                        lower.statement(block, steps);
                    }
                });
            }
        }
    }

    pub(super) fn expression(&mut self, node: Node, out: &mut Vec<Step>) {
        match node.kind() {
            "identifier" | "field_access" => match self.field_of(node) {
                Some((field, object)) if self.own_access(node, object) => self.read(node, field, out),
                _ => {
                    let object = node.child_by_field_name("object");
                    if let Some(object) = object {
                        self.expression(object, out);
                    }
                }
            },
            "assignment_expression" => {
                if let Some(left) = node.child_by_field_name("left") {
                    self.assign(node, left, node.child_by_field_name("right"), out);
                }
            }
            "update_expression" => {
                if let Some(target) = node.named_child(0) {
                    self.assign(node, target, None, out);
                }
            }
            "method_invocation" => self.call(node, out),
            "object_creation_expression" => self.creation(node, out),
            "lambda_expression" => self.lambda(node),
            "method_reference" => {
                let parts = named_children(node);
                if let [object, name] = parts.as_slice()
                    && object.kind() == "this"
                {
                    let own = Some(self.text(*name).to_string());
                    self.later(node, Vec::new(), |_, steps| {
                        steps.push(Step::Call { own, may_throw: true });
                    });
                }
            }
            "ternary_expression" => {
                let parts = ["condition", "consequence", "alternative"].map(|it| node.child_by_field_name(it));
                if let [Some(condition), Some(then), Some(otherwise)] = parts {
                    self.expression(condition, out);
                    let mut yes = vec![Step::Assume(self.checks(condition, true))];
                    let mut no = vec![Step::Assume(self.checks(condition, false))];
                    self.expression(then, &mut yes);
                    self.expression(otherwise, &mut no);
                    out.push(Step::Branch(yes, no));
                }
            }
            "switch_expression" => self.switch(node, out),
            "block" => self.statement(node, out),
            "binary_expression" if short_circuit(node.child_by_field_name("operator").map(|it| self.text(it))) => {
                let parts = ["left", "right"].map(|it| node.child_by_field_name(it));
                if let [Some(left), Some(right)] = parts {
                    self.expression(left, out);
                    let mut skipped = Vec::new();
                    self.expression(right, &mut skipped);
                    out.push(Step::Branch(skipped, Vec::new()));
                }
            }
            _ => named_children(node)
                .into_iter()
                .for_each(|child| self.expression(child, out)),
        }
    }
}
