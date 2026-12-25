//! `equals(Object)` bodies SpotBugs takes as trivial when it weighs a missing `hashCode`: a reference comparison of
//! `this` with the argument (either way round, `==` or `!=`, also through `!`, a `? true : false` or an `if` that
//! returns two literals) or a `return arg instanceof T` with no pattern variable as the only statement, or a body
//! SpotBugs reads as always returning false.
use super::super::super::Context;
use super::falsy::always_false;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::named_children;
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

fn written(node: Node) -> Option<bool> {
    match unwrap(node).kind() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn operand<'t>(context: &Context, node: Node<'t>) -> Node<'t> {
    let node = unwrap(node);
    let to_object = node
        .child_by_field_name("type")
        .is_some_and(|kind| matches!(context.text(kind), "Object" | "java.lang.Object"));
    match node
        .child_by_field_name("value")
        .filter(|_| node.kind() == "cast_expression" && to_object)
    {
        Some(value) => operand(context, value),
        None => node,
    }
}

/// A reference comparison of `this` with the parameter, through any number of `!`.
fn identity(context: &Context, node: Node, parameter: &str) -> bool {
    let node = unwrap(node);
    if node.kind() == "unary_expression" && node.child(0).is_some_and(|operator| context.text(operator) == "!") {
        return node
            .child_by_field_name("operand")
            .is_some_and(|operand| identity(context, operand, parameter));
    }
    let compares = node
        .child_by_field_name("operator")
        .is_some_and(|operator| matches!(context.text(operator), "==" | "!="));
    let side = |field: &str| node.child_by_field_name(field).map(|side| operand(context, side));
    let this = |side: Option<Node>| side.is_some_and(|side| side.kind() == "this");
    let argument =
        |side: Option<Node>| side.is_some_and(|side| side.kind() == "identifier" && context.text(side) == parameter);
    let (left, right) = (side("left"), side("right"));
    let paired = (this(left) && argument(right)) || (argument(left) && this(right));
    node.kind() == "binary_expression" && compares && paired
}

fn two_literals(first: Option<Node>, second: Option<Node>) -> bool {
    let (Some(first), Some(second)) = (first, second) else {
        return false;
    };
    written(first).is_some() && written(second).is_some()
}

fn returned(statement: Node) -> Option<Node> {
    let statement = if statement.kind() == "block" {
        only(statement)?
    } else {
        statement
    };
    (statement.kind() == "return_statement").then(|| {
        named_children(statement)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"))
    })?
}

fn only(block: Node) -> Option<Node> {
    match statements(block).as_slice() {
        [single] => Some(*single),
        _ => None,
    }
}

fn statements(block: Node) -> Vec<Node> {
    code_children(block)
        .into_iter()
        .filter(|part| part.kind() != ";")
        .collect()
}
fn returns_trivially(context: &Context, value: Node, parameter: &str) -> bool {
    let value = unwrap(value);
    let instance = value.kind() == "instanceof_expression"
        && value.child_by_field_name("name").is_none()
        && value.child_by_field_name("pattern").is_none()
        && value
            .child_by_field_name("left")
            .map(|left| operand(context, left))
            .is_some_and(|left| left.kind() == "identifier" && context.text(left) == parameter);
    let ternary = value.kind() == "ternary_expression"
        && value
            .child_by_field_name("condition")
            .is_some_and(|condition| identity(context, condition, parameter))
        && two_literals(
            value.child_by_field_name("consequence"),
            value.child_by_field_name("alternative"),
        );
    instance || ternary || identity(context, value, parameter)
}

/// Whether the body of an `equals(Object)` whose parameter is `parameter` is trivial.
pub fn trivial(context: &Context, body: Node, parameter: &str) -> bool {
    let listed = statements(body);
    if always_false(context, body) {
        return true;
    }
    match listed.as_slice() {
        [single] if single.kind() == "return_statement" => {
            returned(*single).is_some_and(|value| returns_trivially(context, value, parameter))
        }
        [single] if single.kind() == "if_statement" => {
            let alternative = single.child_by_field_name("alternative");
            alternative.is_some() && returns_literals(context, *single, alternative.and_then(returned), parameter)
        }
        [test, last] if test.kind() == "if_statement" && test.child_by_field_name("alternative").is_none() => {
            returns_literals(context, *test, returned(*last), parameter)
        }
        _ => false,
    }
}

fn returns_literals(context: &Context, test: Node, otherwise: Option<Node>, parameter: &str) -> bool {
    let condition = test
        .child_by_field_name("condition")
        .is_some_and(|condition| identity(context, condition, parameter));
    condition && two_literals(test.child_by_field_name("consequence").and_then(returned), otherwise)
}
