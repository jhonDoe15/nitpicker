//! PZLA_PREFER_ZERO_LENGTH_ARRAYS rebuilt from what SpotBugs 4.9.8 reports on test code: a method of the class
//! file whose result is an array and that returns the `null` literal itself, or a conditional whose last branch is
//! (`c ? a : null`; a local holding null, a cast of null or `c ? null : a` is not reported). A `return` that javac
//! separates from its value with other code (inside a `try` with `finally`, a `try` with resources or a
//! `synchronized` block, and the Lombok shapes of these: a `@Synchronized` method, a block after a `@Cleanup` local)
//! is not reported. A lambda body is a method of its own whose result is the erased result
//! of the interface method it implements; an expression body that is `null` counts. Priority 3, once per method,
//! on the line of the first such `return`.
use super::super::idioms::Compiled;
use super::super::{Context, lombok, place};
use crate::engine::source::{named_children, parent};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "PZLA_PREFER_ZERO_LENGTH_ARRAYS";

fn null(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        let value = unwrap(node);
        match value.kind() {
            "null_literal" => true,
            "ternary_expression" => null(value.child_by_field_name("alternative")),
            _ => false,
        }
    })
}

/// Whether javac writes code between the value of the `return` and the return itself.
fn separated(context: &Context, statement: Node) -> bool {
    let mut child = statement;
    while let Some(holder) = parent(child) {
        match holder.kind() {
            "method_declaration" => return lombok::annotated(context, holder, "Synchronized"),
            "constructor_declaration" | "lambda_expression" | "class_body" => return false,
            "block" if cleaned_before(context, holder, child) => return true,
            "try_statement"
                if child.kind() != "finally_clause"
                    && named_children(holder)
                        .iter()
                        .any(|part| part.kind() == "finally_clause") =>
            {
                return true;
            }
            "try_with_resources_statement"
                if holder
                    .child_by_field_name("body")
                    .is_some_and(|body| body.id() == child.id()) =>
            {
                return true;
            }
            "try_with_resources_statement"
                if child.kind() != "finally_clause"
                    && named_children(holder)
                        .iter()
                        .any(|part| part.kind() == "finally_clause") =>
            {
                return true;
            }
            "synchronized_statement" if child.kind() == "block" => return true,
            _ => {}
        }
        child = holder;
    }
    false
}

/// Whether a local Lombok's `@Cleanup` closes is declared in the block before the statement: Lombok wraps the rest
/// of the block in a `try` with `finally`.
fn cleaned_before(context: &Context, block: Node, statement: Node) -> bool {
    named_children(block)
        .into_iter()
        .take_while(|part| part.id() != statement.id())
        .any(|part| part.kind() == "local_variable_declaration" && lombok::annotated(context, part, "Cleanup"))
}

fn returns_null<'a>(context: &Context, method: &Compiled<'a>) -> Option<Node<'a>> {
    if method.lambda {
        let body = method.member.child_by_field_name("body");
        if null(body) {
            return body;
        }
    }
    method
        .nodes
        .iter()
        .copied()
        .find(|node| node.kind() == "return_statement" && null(node.named_child(0)) && !separated(context, *node))
}

pub fn check(context: &Context, methods: &[Compiled]) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    for method in methods {
        let Some(at) = returns_null(context, method) else {
            continue;
        };
        if !matches!(context.resolver.returned_type(at), Some(Type::Array(_))) {
            continue;
        }
        let message = format!("Should {} return a zero length array rather than null?", method.label);
        context.report_listed(
            PATTERN,
            at,
            context.line(at),
            message,
            place::function(&method.label),
            3,
            vec![method.label.clone()],
        );
    }
}
