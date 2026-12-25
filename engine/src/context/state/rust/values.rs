use super::expressions::MUTATING;
use super::{Lower, base, children};
use crate::context::state::facts::{How, Origin, Value};
use crate::engine::source::{SourceFile, parent, walk};
use std::collections::HashSet;
use tree_sitter::Node;

const COMPARISONS: &[&str] = &["==", "!=", "<", ">", "<=", ">="];

pub fn unstable(file: &SourceFile, block: Node) -> HashSet<String> {
    let mut names = HashSet::new();
    walk(block, |node| {
        let target = matches!(node.kind(), "assignment_expression" | "compound_assignment_expr")
            .then(|| node.child_by_field_name("left"))
            .flatten();
        if let Some(target) = target.filter(|target| target.kind() == "identifier") {
            names.insert(file.text[target.byte_range()].to_string());
        }
    });
    names
}

impl Lower<'_> {
    pub(super) fn type_of(&self, object: Node) -> Option<String> {
        match object.kind() {
            "self" => self.holder.clone(),
            "identifier" => {
                let kind = self.local(self.text(object)).cloned().flatten()?;
                let associated = kind
                    .trim_start_matches(['&', ' '])
                    .trim_start_matches("mut ")
                    .split_once("::");
                if associated.is_some_and(|(first, _)| first.starts_with(|c: char| c.is_ascii_uppercase())) {
                    return None;
                }
                let own = base(&kind) == "Self";
                if own {
                    self.holder.clone()
                } else {
                    Some(base(&kind).to_string())
                }
            }
            "field_expression" => {
                let holder = self.type_of(object.child_by_field_name("value")?)?;
                let field = self.text(object.child_by_field_name("field")?);
                self.types.get(&holder)?.get(field).map(|kind| base(kind).to_string())
            }
            _ => None,
        }
    }

    pub(super) fn field_of<'t>(&self, node: Node<'t>) -> Option<(String, Node<'t>)> {
        if node.kind() != "field_expression" {
            return None;
        }
        let name = self.text(node.child_by_field_name("field")?);
        let object = node.child_by_field_name("value")?;
        self.fields
            .iter()
            .any(|field| field == name)
            .then(|| (name.to_string(), object))
    }

    pub(super) fn on_self(&self, object: Node) -> bool {
        self.implementing() && object.kind() == "self"
    }

    fn origin(&self, node: Node) -> Option<Origin> {
        if let Some((field, object)) = self.field_of(node) {
            return self.on_self(object).then_some(Origin::Field(field));
        }
        let name = self.text(node);
        let stable = node.kind() == "identifier" && self.local(name).is_some() && !self.unstable.contains(name);
        stable.then(|| Origin::Name(name.to_string()))
    }

    fn derived(&self, node: Node, how: How) -> Option<Value> {
        self.origin(node).map(|from| Value::Derived { from, how })
    }

    fn call_value(&self, node: Node) -> Value {
        let Some(function) = node.child_by_field_name("function") else {
            return Value::Opaque;
        };
        let arguments = node.child_by_field_name("arguments").map(children).unwrap_or_default();
        let written = self.text(function);
        if written == "Some" {
            return Value::Present;
        }
        if written == "Default::default" {
            return Value::Default;
        }
        let object = function
            .child_by_field_name("value")
            .filter(|_| function.kind() == "field_expression");
        let name = function
            .child_by_field_name("field")
            .map_or(written, |it| self.text(it));
        let read = object.filter(|_| arguments.is_empty()).and_then(|object| {
            let how = match name {
                "len" => How::Length,
                "is_empty" => How::Empty,
                "clone" | "to_owned" | "to_vec" | "to_string" => How::Copy,
                _ => How::Member(name.to_string()),
            };
            self.derived(object, how)
        });
        read.unwrap_or_else(|| {
            let arguments = arguments.iter().map(|argument| self.value(*argument)).collect();
            Value::Call {
                name: name.to_string(),
                arguments,
            }
        })
    }

    fn comparison(&self, node: Node) -> Value {
        let parts = ["left", "right", "operator"].map(|field| node.child_by_field_name(field));
        let [Some(left), Some(right), Some(operator)] = parts else {
            return Value::Opaque;
        };
        let operator = self.text(operator);
        let known = matches!(
            self.value(right),
            Value::Null | Value::Literal { .. } | Value::Constant { .. }
        );
        let compared = (known && COMPARISONS.contains(&operator))
            .then(|| How::Compare(format!("{operator} {}", self.text(right))));
        compared
            .and_then(|how| self.derived(left, how))
            .unwrap_or(Value::Opaque)
    }

    pub(super) fn value(&self, node: Node) -> Value {
        let literal = || Value::Literal {
            text: self.text(node).to_string(),
        };
        let constant = || Value::Constant {
            text: self.text(node).to_string(),
        };
        match node.kind() {
            "boolean_literal" if self.text(node) == "true" => Value::True,
            "boolean_literal" => Value::False,
            kind if kind.ends_with("_literal") => literal(),
            "unary_expression" if self.text(node).starts_with('-') => literal(),
            "scoped_identifier" => constant(),
            "identifier" if self.text(node) == "None" => Value::Null,
            "identifier" => self.derived(node, How::Same).unwrap_or_else(|| {
                let capital = self.text(node).starts_with(|c: char| c.is_ascii_uppercase());
                if capital { constant() } else { Value::Opaque }
            }),
            "field_expression" => self.derived(node, How::Same).unwrap_or_else(|| {
                let object = node.child_by_field_name("value");
                let name = node
                    .child_by_field_name("field")
                    .map_or("", |it| self.text(it))
                    .to_string();
                object
                    .and_then(|it| self.derived(it, How::Member(name)))
                    .unwrap_or(Value::Opaque)
            }),
            "struct_expression" | "array_expression" | "closure_expression" | "tuple_expression" => Value::Present,
            "parenthesized_expression" => node.named_child(0).map_or(Value::Opaque, |inner| self.value(inner)),
            "binary_expression" => self.comparison(node),
            "call_expression" => self.call_value(node),
            _ => Value::Opaque,
        }
    }
}

fn written(file: &SourceFile, node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    let is = |field: &str| holder.child_by_field_name(field) == Some(node);
    let text = |node: Node| &file.text[node.byte_range()];
    match holder.kind() {
        "assignment_expression" | "compound_assignment_expr" => is("left"),
        "reference_expression" => children(holder).iter().any(|it| it.kind() == "mutable_specifier"),
        "field_expression" if is("value") => {
            let called = parent(holder).is_some_and(|call| call.kind() == "call_expression");
            let name = holder.child_by_field_name("field").map_or("", text);
            (called && MUTATING.contains(&name)) || written(file, holder)
        }
        "index_expression" | "parenthesized_expression" | "unary_expression" | "tuple_expression" => {
            written(file, holder)
        }
        "match_expression" | "let_declaration" | "let_condition" => text(holder).contains("ref mut "),
        "array_expression" | "arguments" | "field_initializer" => assigned(holder),
        _ => false,
    }
}

fn assigned(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "assignment_expression" => holder.child_by_field_name("left") == Some(node),
        "array_expression"
        | "arguments"
        | "call_expression"
        | "tuple_expression"
        | "field_initializer"
        | "field_initializer_list"
        | "struct_expression" => assigned(holder),
        _ => false,
    }
}

fn destructured(file: &SourceFile, pattern: Node, owner: &str) -> Vec<String> {
    let text = |node: Node| &file.text[node.byte_range()];
    let named = pattern.child_by_field_name("type").map(|it| base(text(it)));
    let mutable = crate::engine::source::ancestor(pattern, &["function_item"])
        .is_some_and(|function| text(function).contains("mut"));
    if !mutable || !named.is_some_and(|name| name == owner || name == "Self") {
        return Vec::new();
    }
    children(pattern)
        .into_iter()
        .filter(|item| item.kind() == "field_pattern")
        .filter_map(|item| item.child_by_field_name("name").or_else(|| item.named_child(0)))
        .map(|name| text(name).to_string())
        .collect()
}

pub(super) fn unaccounted(lower: &Lower, places: &[Node]) -> Vec<String> {
    let mut found = Vec::new();
    for &node in places {
        if node.kind() == "struct_pattern" {
            found.extend(destructured(lower.file, node, &lower.owner));
        }
        let Some((field, _)) = lower.field_of(node) else {
            continue;
        };
        let listed = lower.accounted.contains(&node.id()) || super::owners::tested(lower.file, node);
        if !listed && written(lower.file, node) {
            found.push(field);
        }
    }
    found
}
