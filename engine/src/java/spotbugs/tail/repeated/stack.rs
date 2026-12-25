use super::super::super::Context;
use crate::engine::source::parent;
use crate::java::types::expr::Binding;
use tree_sitter::Node;

fn wrapped(node: Node) -> Node {
    let mut child = node;
    while let Some(up) = parent(child) {
        if up.kind() != "parenthesized_expression" {
            break;
        }
        child = up;
    }
    child
}

pub fn guard(node: Node) -> Option<Node> {
    let mut node = node;
    loop {
        let up = parent(wrapped(node))?;
        let negation = up.kind() == "unary_expression" && up.child(0).is_some_and(|sign| sign.kind() == "!");
        if !negation {
            return Some(up);
        }
        node = up;
    }
}

pub fn fresh(context: &Context, node: Node) -> bool {
    let mut node = node;
    loop {
        let child = wrapped(node);
        let Some(up) = parent(child) else { return false };
        let is = |field: &str| {
            up.child_by_field_name(field)
                .is_some_and(|part| part.id() == child.id())
        };
        match up.kind() {
            "expression_statement"
            | "while_statement"
            | "for_statement"
            | "do_statement"
            | "return_statement"
            | "throw_statement"
            | "yield_statement"
            | "assert_statement"
            | "if_statement"
            | "switch_expression"
            | "switch_statement"
            | "switch_rule"
            | "local_variable_declaration" => return true,
            "variable_declarator" => {
                return parent(up).is_some_and(|holder| holder.kind() == "local_variable_declaration");
            }
            "lambda_expression" => return is("body"),
            "unary_expression" | "cast_expression" | "ternary_expression" => node = up,
            "binary_expression" => {
                let left = up.child_by_field_name("left");
                let concat = left.is_some_and(|part| part.kind() == "string_literal");
                let logical = up
                    .child_by_field_name("operator")
                    .is_some_and(|op| matches!(op.kind(), "&&" | "||"));
                if !(is("left") || logical || concat) {
                    return false;
                }
                node = up;
            }
            "assignment_expression" => {
                let plain = up.child_by_field_name("operator").is_some_and(|op| op.kind() == "=");
                let target = up
                    .child_by_field_name("left")
                    .filter(|target| target.kind() == "identifier");
                return plain
                    && is("right")
                    && target.is_some_and(|target| {
                        matches!(
                            context.resolver.binding(target, context.text(target)),
                            Some(Binding::Local(_))
                        )
                    });
            }
            "argument_list" => {
                let Some(call) = parent(up).filter(|call| call.kind() == "method_invocation") else {
                    return false;
                };
                let first = up.named_child(0).is_some_and(|part| part.id() == child.id());
                let fixed = context
                    .resolver
                    .resolve_call(call)
                    .is_some_and(|found| found.method.is_static);
                if !(first && fixed) {
                    return false;
                }
                node = call;
            }
            _ => return false,
        }
    }
}
