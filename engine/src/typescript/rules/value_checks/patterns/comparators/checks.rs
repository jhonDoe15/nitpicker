//! `missing-checks.mts`: tests that treat a missing left side and a missing right side alike.
use super::outcomes::{Comparator, is_non_zero_number, leaves};
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, unwrap};
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashSet;

fn names_in(node: Node) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        if current.is("Identifier")
            && let Some(name) = current.name()
        {
            names.insert(name.into_owned());
        }
        pending.extend(current.children());
    }
    names
}

fn is_missing_value(node: Node) -> bool {
    (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
        || (node.is("Literal") && node.get("value") == Value::Null && node.text("raw").as_deref() == Some("null"))
}

fn comparison_operand<'v>(node: Node<'v>, operators: &[&str]) -> Option<Node<'v>> {
    let operator = node.text("operator")?;
    if !operators.contains(&operator.as_ref()) {
        return None;
    }
    let (left, right) = (node.node("left")?, node.node("right")?);
    if is_missing_value(right) {
        Some(left)
    } else if is_missing_value(left) {
        Some(right)
    } else {
        None
    }
}

pub fn missing_operand(node: Node) -> Option<Node> {
    if node.is("UnaryExpression") && node.text("operator").as_deref() == Some("!") {
        return node.node("argument");
    }
    if node.is("BinaryExpression") {
        comparison_operand(node, &["==", "==="])
    } else {
        None
    }
}

pub fn present_operand(node: Node) -> Option<Node> {
    if !node.is("BinaryExpression") {
        return if node.is("UnaryExpression") { None } else { Some(node) };
    }
    comparison_operand(node, &["!=", "!=="])
}

pub fn or_arms(node: Node) -> Vec<Node> {
    logical_arms(node, "||")
}

pub fn and_arms(node: Node) -> Vec<Node> {
    logical_arms(node, "&&")
}

fn logical_arms<'v>(node: Node<'v>, operator: &str) -> Vec<Node<'v>> {
    let value = unwrap(node, ASSERTION_FORMS);
    if value.is("LogicalExpression") && value.text("operator").as_deref() == Some(operator) {
        value.node("left").into_iter().chain(value.node("right")).collect()
    } else {
        Vec::new()
    }
}

fn covers_both_sides(nodes: &[Node], operand_of: fn(Node) -> Option<Node>, comparator: &Comparator) -> bool {
    let mut sides = HashSet::new();
    for node in nodes {
        let names = operand_of(*node).map(names_in).unwrap_or_default();
        let (left, right) = (names.contains(&comparator.left), names.contains(&comparator.right));
        if left != right {
            sides.insert(if left { &comparator.left } else { &comparator.right });
        }
    }
    sides.len() == 2
}

pub fn tests_missing_both_sides(test: Node, comparator: &Comparator) -> bool {
    covers_both_sides(&leaves(test, or_arms), missing_operand, comparator)
}

pub fn tests_present_both_sides(test: Node, comparator: &Comparator) -> bool {
    covers_both_sides(&leaves(test, and_arms), present_operand, comparator)
}

pub fn is_side_independent(node: Option<Node>, comparator: &Comparator) -> bool {
    let Some(node) = node else { return false };
    let value = unwrap(node, ASSERTION_FORMS);
    let inner = if value.is("UnaryExpression") && value.text("operator").as_deref() == Some("-") {
        value.node("argument").unwrap_or(value)
    } else {
        value
    };
    let names = names_in(inner);
    !names.contains(&comparator.left)
        && !names.contains(&comparator.right)
        && (is_non_zero_number(value) || inner.is("Identifier"))
}
