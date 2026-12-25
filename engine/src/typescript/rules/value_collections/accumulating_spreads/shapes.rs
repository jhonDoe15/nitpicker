//! `spread-shapes.mts`: the spreads that copy a bounded amount.
use crate::typescript::rules::support::view::{Node, Value};

pub const LOOPS: &[&str] = &[
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
];

fn is_number(node: Option<Node>) -> bool {
    let Some(node) = node else { return false };
    let literal = if node.is("UnaryExpression") && node.text("operator").as_deref() == Some("-") {
        node.node("argument")
    } else {
        Some(node)
    };
    literal.is_some_and(|literal| literal.is("Literal") && matches!(literal.get("value"), Value::Number(_)))
}

fn is_bounding_slice(array: Node) -> bool {
    let Some(member) = array.parent() else { return false };
    let call = member.parent();
    let sliced = member.is("MemberExpression")
        && member.node("object") == Some(array)
        && !member.flag("computed")
        && member.node("property").and_then(|property| property.name()).as_deref() == Some("slice");
    let Some(call) = call.filter(|call| sliced && call.is("CallExpression") && call.node("callee") == Some(member))
    else {
        return false;
    };
    let arguments = call.list("arguments");
    let start = arguments.first().copied().flatten();
    match arguments.len() {
        2 => is_number(start) && is_number(arguments[1]),
        1 => start.is_some_and(|start| start.is("UnaryExpression")) && is_number(start),
        _ => false,
    }
}

/// `isFixedShape`.
pub fn is_fixed_shape(spread: Node) -> bool {
    let Some(container) = spread.parent() else { return false };
    if container.is("ObjectExpression") {
        return container
            .nodes("properties")
            .into_iter()
            .all(|property| property == spread || (property.is("Property") && !property.flag("computed")));
    }
    container.is("ArrayExpression") && is_bounding_slice(container)
}
