use crate::context::Shape;
use crate::engine::source::{SourceFile, named_children, unparenthesized, walk};
use std::collections::HashSet;
use tree_sitter::Node;

const STATEMENT_KINDS: &[&str] = &["local_variable_declaration", "explicit_constructor_invocation"];
const NOT_STATEMENTS: &[&str] = &["block", "empty_statement", "labeled_statement"];
const CONSTANTS: &[&str] = &["true", "false", "null_literal"];

fn is_statement(kind: &str) -> bool {
    STATEMENT_KINDS.contains(&kind) || (kind.ends_with("_statement") && !NOT_STATEMENTS.contains(&kind))
}

pub fn statements_in(node: Node) -> u32 {
    let mut count = 0;
    walk(node, |inner| count += u32::from(is_statement(inner.kind())));
    count
}

fn statements(body: Node) -> Vec<Node> {
    named_children(body)
        .into_iter()
        .filter(|statement| is_statement(statement.kind()))
        .collect()
}

fn expression(statement: Node) -> Option<Node> {
    match statement.kind() {
        "return_statement" | "expression_statement" => statement.named_child(0).map(unparenthesized),
        _ => None,
    }
}

fn returns_this(statement: Node) -> bool {
    statement.kind() == "return_statement" && expression(statement).is_some_and(|value| value.kind() == "this")
}

pub struct Scope<'s> {
    pub file: &'s SourceFile,
    pub parameters: &'s [&'s str],
    pub fields: &'s HashSet<String>,
}

impl Scope<'_> {
    fn parameter(&self, node: Node) -> bool {
        let node = unparenthesized(node);
        node.kind() == "identifier" && self.parameters.contains(&self.file.text_of(node))
    }

    fn field(&self, node: Node) -> bool {
        let node = unparenthesized(node);
        match node.kind() {
            "identifier" => {
                let name = self.file.text_of(node);
                self.fields.contains(name) && !self.parameters.contains(&name)
            }
            "field_access" => node
                .child_by_field_name("object")
                .is_some_and(|object| object.kind() == "this"),
            _ => false,
        }
    }

    fn stored(&self, node: Node) -> bool {
        let node = unparenthesized(node);
        let kind = node.kind();
        if self.parameter(node) || kind.ends_with("_literal") || CONSTANTS.contains(&kind) {
            return true;
        }
        kind == "object_creation_expression"
            && node.child_by_field_name("arguments").is_some_and(|arguments| {
                let plain = |argument: Node| self.parameter(argument) || argument.kind().ends_with("_literal");
                named_children(arguments).into_iter().all(plain)
            })
    }

    fn assignment<'t>(&self, statement: Node<'t>) -> Option<(Node<'t>, Node<'t>)> {
        let assignment = expression(statement).filter(|node| node.kind() == "assignment_expression")?;
        let operator = assignment
            .child_by_field_name("operator")
            .map(|operator| operator.kind());
        if operator.is_some_and(|operator| operator != "=") {
            return None;
        }
        let left = assignment.child_by_field_name("left")?;
        let right = assignment.child_by_field_name("right")?;
        self.field(left).then_some((left, right))
    }

    fn stores_parameter(&self, statement: Node) -> bool {
        self.assignment(statement)
            .is_some_and(|(_, right)| self.parameter(right))
    }

    fn stores_value(&self, statement: Node) -> bool {
        self.assignment(statement).is_some_and(|(_, right)| self.stored(right))
    }

    fn hands_on(&self, call: Node) -> bool {
        let Some(arguments) = call.child_by_field_name("arguments") else {
            return false;
        };
        let passed: Vec<&str> = named_children(arguments)
            .into_iter()
            .map(|argument| self.file.text_of(argument))
            .collect();
        let own = |object: Node| matches!(object.kind(), "this" | "super") || self.field(object);
        call.child_by_field_name("object").is_none_or(own) && passed == self.parameters
    }

    fn passes_on(&self, value: Node) -> bool {
        value.kind() == "method_invocation" && self.hands_on(value)
    }

    pub fn method_shape(&self, body: Node) -> Shape {
        let one = self.parameters.len() == 1;
        match statements(body).as_slice() {
            [only] if only.kind() == "return_statement" => match expression(*only) {
                Some(value) if self.parameters.is_empty() && self.field(value) => Shape::Accessor,
                Some(value) if value.kind() == "object_creation_expression" => Shape::Factory,
                Some(value) if self.passes_on(value) => Shape::PassThrough,
                _ => Shape::Body,
            },
            [only] => match expression(*only) {
                Some(value) if self.passes_on(value) => Shape::PassThrough,
                _ if one && self.stores_parameter(*only) => Shape::Accessor,
                _ => Shape::Body,
            },
            [set, back] if one && self.stores_parameter(*set) && returns_this(*back) => Shape::Accessor,
            _ => Shape::Body,
        }
    }

    pub fn constructor_shape(&self, body: Node) -> Shape {
        let wiring = statements(body)
            .into_iter()
            .all(|statement| statement.kind() == "explicit_constructor_invocation" || self.stores_value(statement));
        if wiring { Shape::Accessor } else { Shape::Body }
    }
}
