//! How many times SpotBugs meets a node of the source. javac copies a `finally` block once where the `try` block or a
//! `catch` block can end normally, once for each `return`, `break` or `continue` that leaves them, and once for the
//! exception path; a `finally` inside a `finally` is copied with it. SpotBugs meets the copies a path reaches
//! (`exits`).
use super::super::Context;
use crate::engine::source::{children, parent};
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

/// The copies of a node in the code of the method or lambda `unit`: all of them with `raw`, else those SpotBugs
/// meets.
pub fn copies(context: &Context, node: Node, unit: Node, raw: bool) -> usize {
    let mut count = 1;
    let mut current = parent(node);
    while let Some(holder) = current.filter(|holder| holder.id() != unit.id()) {
        if holder.kind() == "finally_clause" {
            count *= parent(holder).map_or(1, |statement| exits(context, statement, raw));
        }
        current = parent(holder);
    }
    count
}

/// The copies of a `try` statement's `finally` block: one for each way out of the `try` block and the `catch` blocks
/// that runs it on the normal path, and one for the exception path. SpotBugs leaves out the `catch` blocks and the
/// exception path when the `try` block cannot throw, as code no path reaches; with `raw` all are counted, as they
/// stand in the class file.
fn exits(context: &Context, statement: Node, raw: bool) -> usize {
    let body = statement.child_by_field_name("body");
    let throws = body.is_some_and(may_throw);
    let mut blocks: Vec<Node> = body.into_iter().collect();
    if raw || throws {
        for clause in children(statement)
            .into_iter()
            .filter(|clause| clause.kind() == "catch_clause")
        {
            blocks.extend(clause.child_by_field_name("body"));
        }
    }
    let thrown = raw || blocks.iter().any(|block| may_throw(*block));
    usize::from(thrown)
        + blocks
            .iter()
            .map(|block| usize::from(!abrupt(*block)) + jumps(context, *block, statement))
            .sum::<usize>()
}

/// Whether code can throw, which gives the `finally` block its exception-path copy: a call, an object or array
/// created, a `throw`, an array element, a cast, a division, a lock taken or a field of another object.
fn may_throw(node: Node) -> bool {
    let throws = match node.kind() {
        "method_invocation"
        | "object_creation_expression"
        | "array_creation_expression"
        | "explicit_constructor_invocation" => true,
        "throw_statement"
        | "array_access"
        | "cast_expression"
        | "synchronized_statement"
        | "enhanced_for_statement"
        | "assert_statement" => true,
        "field_access" => node
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() != "this"),
        "binary_expression" => node
            .child_by_field_name("operator")
            .is_some_and(|operator| matches!(operator.kind(), "/" | "%")),
        _ => false,
    };
    throws
        || children(node)
            .into_iter()
            .any(|child| child.kind() != "lambda_expression" && child.kind() != "class_body" && may_throw(child))
}

/// Whether a statement cannot end normally.
fn abrupt(statement: Node) -> bool {
    match statement.kind() {
        "return_statement" | "throw_statement" | "break_statement" | "continue_statement" => true,
        "block" => children(statement)
            .into_iter()
            .filter(|part| part.is_named() && !part.kind().ends_with("comment"))
            .next_back()
            .is_some_and(abrupt),
        "if_statement" => {
            let branch = |name| statement.child_by_field_name(name).is_some_and(abrupt);
            branch("consequence") && branch("alternative")
        }
        _ => false,
    }
}

/// The `return`, `break` and `continue` statements in a block that leave the `try` statement around it.
fn jumps(context: &Context, node: Node, statement: Node) -> usize {
    let mut count = 0;
    for child in children(node) {
        if child.kind() == "lambda_expression"
            || child.kind() == "class_body"
            || TYPE_DECLARATIONS.contains(&child.kind())
        {
            continue;
        }
        let leaves = match child.kind() {
            "return_statement" => true,
            "break_statement" | "continue_statement" => target_outside(context, child, statement),
            _ => false,
        };
        count += usize::from(leaves) + jumps(context, child, statement);
    }
    count
}

/// Whether a `break` or `continue` goes to a statement around the `try` statement.
fn target_outside(context: &Context, jump: Node, statement: Node) -> bool {
    let label = children(jump)
        .into_iter()
        .find(|part| part.kind() == "identifier")
        .map(|label| context.text(label));
    let mut current = parent(jump);
    while let Some(holder) = current.filter(|holder| holder.id() != statement.id()) {
        let target = match label {
            None => {
                matches!(
                    holder.kind(),
                    "for_statement" | "enhanced_for_statement" | "while_statement" | "do_statement"
                ) || jump.kind() == "break_statement" && holder.kind() == "switch_block"
            }
            Some(label) => {
                holder.kind() == "labeled_statement"
                    && children(holder)
                        .into_iter()
                        .find(|part| part.kind() == "identifier")
                        .is_some_and(|name| context.text(name) == label)
            }
        };
        if target {
            return false;
        }
        current = parent(holder);
    }
    true
}
