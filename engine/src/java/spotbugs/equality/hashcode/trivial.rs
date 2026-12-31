//! `equals(Object)` bodies SpotBugs takes as trivial when it weighs a missing `hashCode`: a reference comparison of
//! `this` with the argument (either way round, `==` or `!=`, also through `!`, a `? true : false` or an `if` that
//! returns two literals) or a `return arg instanceof T` with no pattern variable as the only statement, or a body
//! SpotBugs reads as always returning false.
use super::super::super::Context;
use super::falsy::always_false;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::named_children;
use crate::java::types::completion::literal_truth;
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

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
    literal_truth(first).is_some() && literal_truth(second).is_some()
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

/// The value a body returns that does nothing else.
pub fn only_value(body: Node) -> Option<Node> {
    returned(only(body)?)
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

/// A comparison of two of `this`, the parameter and a leading `null`.
fn plain(context: &Context, node: Node, parameter: &str) -> bool {
    let node = unwrap(node);
    let side = |field: &str| node.child_by_field_name(field).map(|side| operand(context, side));
    let known = |side: Node| side.kind() == "this" || (side.kind() == "identifier" && context.text(side) == parameter);
    let compares = node
        .child_by_field_name("operator")
        .is_some_and(|operator| matches!(context.text(operator), "==" | "!="));
    let left = side("left").is_some_and(|left| known(left) || left.kind() == "null_literal");
    let both = node.kind() == "binary_expression" && compares && left && side("right").is_some_and(known);
    both || identity(context, node, parameter)
}

/// Whether the body only returns what one test of `this` against the parameter says.
fn single(body: Node, value: impl Fn(Node) -> bool, test: impl Fn(Node) -> bool) -> bool {
    let picks = |chosen: Node, otherwise: Option<Node>| {
        chosen.child_by_field_name("condition").is_some_and(&test)
            && two_literals(chosen.child_by_field_name("consequence").and_then(returned), otherwise)
    };
    match statements(body).as_slice() {
        [single] if single.kind() == "return_statement" => returned(*single).is_some_and(value),
        [single] if single.kind() == "if_statement" => single
            .child_by_field_name("alternative")
            .is_some_and(|alternative| picks(*single, returned(alternative))),
        [test, last] if test.kind() == "if_statement" && test.child_by_field_name("alternative").is_none() => {
            picks(*test, returned(*last))
        }
        _ => false,
    }
}

/// Whether the body of an `equals(Object)` whose parameter is `parameter` is trivial.
pub fn trivial(context: &Context, body: Node, parameter: &str) -> bool {
    always_false(context, body)
        || single(
            body,
            |value| returns_trivially(context, value, parameter),
            |condition| identity(context, condition, parameter),
        )
}

/// Whether the body does what the `equals` of `Object` does, or its opposite.
pub fn like_object(context: &Context, body: Node, parameter: &str) -> bool {
    let test = |condition: Node| plain(context, condition, parameter);
    let value = |value: Node| {
        let value = unwrap(value);
        let ternary = value.kind() == "ternary_expression"
            && value.child_by_field_name("condition").is_some_and(test)
            && two_literals(
                value.child_by_field_name("consequence"),
                value.child_by_field_name("alternative"),
            );
        ternary || test(value)
    };
    single(body, value, test)
}
