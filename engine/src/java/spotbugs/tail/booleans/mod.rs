use super::super::idioms::Compiled;
use super::super::taint::lines;
use super::super::{Context, folds, place};
use crate::engine::source::{named_children, parent};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::Type;
use std::collections::HashSet;
use tree_sitter::Node;

pub const RULE: &str = "QBA_QUESTIONABLE_BOOLEAN_ASSIGNMENT";

fn tested(context: &Context, mut node: Node) -> bool {
    while let Some(up) = parent(node) {
        match up.kind() {
            "parenthesized_expression" => node = up,
            "if_statement" | "while_statement" | "do_statement" | "for_statement" | "ternary_expression" => {
                return up.child_by_field_name("condition") == Some(node);
            }
            "unary_expression" => return up.child(0).is_some_and(|op| op.kind() == "!"),
            "binary_expression" => {
                let Some(op) = up.child_by_field_name("operator") else {
                    return false;
                };
                return match context.text(op) {
                    "&&" | "||" => true,
                    "==" | "!=" if up.child_by_field_name("left") == Some(node) => {
                        up.child_by_field_name("right").is_some_and(|right| {
                            folds::fixed(context, Some(right)) == Some(false)
                                || folds::number(context, right) == Some(0)
                        })
                    }
                    _ => false,
                };
            }
            _ => return false,
        }
    }
    false
}

fn literal_assignment(context: &Context, node: Node) -> bool {
    let Some(left) = node.child_by_field_name("left").map(unwrap) else {
        return false;
    };
    let Some(right) = node.child_by_field_name("right") else {
        return false;
    };
    left.kind() == "identifier"
        && node.child_by_field_name("operator").is_some_and(|op| op.kind() == "=")
        && matches!(
            context.resolver.binding(left, context.text(left)),
            Some(Binding::Local(Some(Type::Primitive("boolean"))))
        )
        && (folds::fixed(context, Some(right)).is_some() || matches!(folds::number(context, right), Some(0 | 1)))
}

fn first_statement(node: Node) -> Option<Node> {
    if node.kind() == "block" {
        named_children(node).into_iter().find(|part| !part.is_extra())
    } else {
        Some(node)
    }
}

fn adjacent_condition(mut node: Node) -> Option<Node> {
    while let Some(up) = parent(node) {
        match up.kind() {
            "parenthesized_expression" | "unary_expression" => node = up,
            "if_statement" | "do_statement" if up.child_by_field_name("condition") == Some(node) => {
                let next = || {
                    std::iter::successors(up.next_named_sibling(), |s| s.next_named_sibling()).find(|s| !s.is_extra())
                };
                let statement = if up.kind() == "do_statement" {
                    next()?
                } else {
                    first_statement(up.child_by_field_name("consequence")?).or_else(next)?
                };
                if statement.child_by_field_name("init").is_some()
                    || !matches!(statement.kind(), "if_statement" | "while_statement" | "for_statement")
                {
                    return None;
                }
                return statement.child_by_field_name("condition").map(unwrap);
            }
            _ => return None,
        }
    }
    None
}

pub fn check(context: &Context, methods: &[Compiled]) {
    if !context.wants(&[RULE]) {
        return;
    }
    for method in methods {
        let mut seen = HashSet::new();
        let mut adjacent = HashSet::new();
        for &node in method
            .nodes
            .iter()
            .filter(|node| node.kind() == "assignment_expression")
        {
            if adjacent.contains(&node.id()) || !tested(context, node) || !literal_assignment(context, node) {
                continue;
            }
            if let Some(next) = adjacent_condition(node) {
                adjacent.insert(next.id());
            }
            let line = lines::after(context, node);
            if seen.insert(line) {
                let label = &method.label;
                let message = format!("{label} assigns boolean literal in boolean expression");
                context.report_listed(
                    RULE,
                    node,
                    line,
                    message,
                    place::function(label),
                    1,
                    vec![label.clone()],
                );
            }
        }
    }
}
