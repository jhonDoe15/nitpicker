//! What a piece of a loop or method holds that ends it early: jumps, returns and throws, not those of classes and
//! lambdas declared inside.
use super::super::Context;
use crate::engine::source::{children, named_children, parent};
use tree_sitter::Node;

const LOOPS: &[&str] = &["while_statement", "do_statement", "for_statement", "enhanced_for_statement"];

/// Calls `see` on the node and what is inside it, except the code of classes and lambdas; `see` says whether to go on
/// inside a node.
pub fn inside<'a>(node: Node<'a>, see: &mut dyn FnMut(Node<'a>) -> bool) {
    if matches!(node.kind(), "class_body" | "lambda_expression") || !see(node) {
        return;
    }
    for part in children(node) {
        inside(part, see);
    }
}

pub fn is_loop(node: Node) -> bool {
    LOOPS.contains(&node.kind())
}

/// Whether a `break` or `continue` goes past `around`, a statement it is in.
pub fn goes_past(context: &Context, jump: Node, around: Node) -> bool {
    let label = named_children(jump)
        .into_iter()
        .find(|part| part.kind() == "identifier")
        .map(|label| context.text(label));
    let breaks = jump.kind() == "break_statement";
    let mut at = parent(jump);
    while let Some(node) = at {
        let target = match label {
            Some(label) => {
                node.kind() == "labeled_statement"
                    && named_children(node)
                        .first()
                        .is_some_and(|name| context.text(*name) == label)
            }
            None => is_loop(node) || breaks && matches!(node.kind(), "switch_expression" | "switch_statement"),
        };
        if target {
            let inside = node.start_byte() > around.start_byte();
            let own = node == around || label.is_some() && parent(around) == Some(node);
            return !inside && (breaks || !own);
        }
        if node == around && label.is_none() {
            return false;
        }
        at = parent(node);
    }
    true
}

/// Whether the statement can end by a jump out of it, a return or a throw, those of a `catch` left out when `caught`.
pub fn leaves(context: &Context, statement: Node, around: Node, caught: bool) -> bool {
    let mut found = false;
    inside(statement, &mut |node| {
        match node.kind() {
            "return_statement" | "throw_statement" => found = true,
            "break_statement" | "continue_statement" => found |= goes_past(context, node, around),
            "catch_clause" => return caught,
            _ => {}
        }
        !found
    });
    found
}
