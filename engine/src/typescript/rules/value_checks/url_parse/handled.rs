//! The contexts that handle a failure: a `try` with a `catch`, a promise `catch`, and the guards of `handled-contexts`.
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::{Node, Value};

fn name_is(node: Option<Node>, expected: &str) -> bool {
    node.and_then(|node| node.name()).as_deref() == Some(expected)
}

pub fn is_promise_caught(node: Node) -> bool {
    let Some(handler) = node.ancestors().find(|ancestor| is_function(*ancestor)) else {
        return false;
    };
    let Some(then) = handler.parent().filter(|then| then.is("CallExpression")) else {
        return false;
    };
    let arguments = then.list("arguments");
    if arguments.first().copied().flatten() != Some(handler) {
        return false;
    }
    let Some(callee) = then.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    name_is(callee.node("property"), "then")
        && (arguments.len() > 1
            || then
                .parent()
                .is_some_and(|parent| parent.is("MemberExpression") && name_is(parent.node("property"), "catch")))
}

pub fn is_percent_test(node: Node) -> bool {
    let Some(callee) = node.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let Some(object) = callee.node("object").filter(|object| object.is("Literal")) else {
        return false;
    };
    let pattern = match object.get("regex") {
        Value::Node(index) => object.view.at(index).text("pattern"),
        _ => None,
    };
    pattern.is_some_and(|pattern| pattern.contains('%')) && name_is(callee.node("property"), "test")
}

pub fn function_of(node: Node) -> Option<Node> {
    node.ancestors()
        .find(|ancestor| is_function(*ancestor) || ancestor.is("Program"))
}
