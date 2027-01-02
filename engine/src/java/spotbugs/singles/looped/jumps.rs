//! What a piece of a loop or method holds that ends it early: jumps, returns and throws, not those of classes and
//! lambdas declared inside.
use super::super::Context;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::completion::literal_truth;
use crate::java::types::model::Type;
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

/// Whether a `continue` in the statement goes on with the loop `around` it.
pub fn goes_on(context: &Context, statement: Node, around: Node) -> bool {
    let mut found = false;
    inside(statement, &mut |node| {
        if node.kind() == "continue_statement" && !goes_past(context, node, around) {
            let mut at = parent(node);
            while let Some(up) = at.filter(|up| *up != around && !is_loop(*up)) {
                at = parent(up);
            }
            let labelled = named_children(node).iter().any(|part| part.kind() == "identifier");
            found |= labelled || at == Some(around);
        }
        !found
    });
    found
}

/// Whether the code after the statement is a jump back to the start of a loop around it: javac then lets the jumps out
/// of the statement go there at once.
pub fn ends_loop(context: &Context, statement: Node) -> bool {
    let mut below = statement;
    while let Some(at) = parent(below) {
        let rest = || {
            let mut after = named_children(at)
                .into_iter()
                .filter(|part| part.start_byte() >= below.end_byte() && !part.kind().ends_with("comment"));
            after.all(|part| part.kind() == "continue_statement" && part.named_child_count() == 0)
        };
        let on = match at.kind() {
            "block" => rest(),
            "if_statement" | "labeled_statement" => true,
            "while_statement" => return !alone(statement, at),
            "for_statement" => return at.child_by_field_name("update").is_none() && !alone(statement, at),
            "enhanced_for_statement" => {
                let value = at.child_by_field_name("value");
                return value.is_some_and(|value| !matches!(context.resolver.type_of(value), Some(Type::Array(_))));
            }
            _ => false,
        };
        if !on {
            return false;
        }
        below = at;
    }
    false
}

/// Whether the statement is all that a loop without a test does.
fn alone(statement: Node, around: Node) -> bool {
    let tested = around
        .child_by_field_name("condition")
        .is_some_and(|test| literal_truth(test) != Some(true));
    let mut at = parent(statement);
    while let Some(up) = at.filter(|up| up.kind() == "block" && super::statements(*up).len() == 1) {
        at = parent(up);
    }
    !tested && at == Some(around)
}
