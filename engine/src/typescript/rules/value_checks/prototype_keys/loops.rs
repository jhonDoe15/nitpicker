//! The loops that visit every key of an input object. Ported from `loop-keys.mts`.
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, is_function, unwrap};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

pub struct KeyLoop<'v> {
    pub key: String,
    pub body: Node<'v>,
    pub source: Option<Node<'v>>,
}

pub fn name_is(node: Option<Node>, expected: &str) -> bool {
    node.and_then(|node| node.name()).as_deref() == Some(expected)
}

fn key_list_call(node: Node) -> Option<Node> {
    let value = unwrap(node, ASSERTION_FORMS);
    let callee = value.node("callee")?;
    let listed = value.is("CallExpression")
        && callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee
            .node("object")
            .is_some_and(|object| object.is("Identifier") && name_is(Some(object), "Object"))
        && callee
            .node("property")
            .and_then(|property| property.name())
            .is_some_and(|name| name == "keys" || name == "entries");
    listed.then_some(value)
}

fn key_name_of(pattern: Option<Node>) -> Option<String> {
    let pattern = pattern?;
    let first = if pattern.is("Identifier") {
        return pattern.name().map(Cow::into_owned);
    } else if pattern.is("ArrayPattern") {
        pattern.list("elements").first().copied().flatten()
    } else {
        None
    };
    first
        .filter(|first| first.is("Identifier"))
        .and_then(|first| first.name())
        .map(Cow::into_owned)
}

fn for_each_loop(node: Node) -> Option<KeyLoop> {
    let callback = node.list("arguments").first().copied().flatten()?;
    let callee = node.node("callee")?;
    let list = if callee.is("MemberExpression") && name_is(callee.node("property"), "forEach") {
        key_list_call(callee.node("object")?)
    } else {
        None
    };
    if !is_function(callback) {
        return None;
    }
    let key = key_name_of(callback.list("params").first().copied().flatten())?;
    let list = list?;
    Some(KeyLoop {
        key,
        body: callback.node("body")?,
        source: list.list("arguments").first().copied().flatten(),
    })
}

pub fn loop_of(node: Node) -> Option<KeyLoop> {
    if node.is("CallExpression") {
        return for_each_loop(node);
    }
    if !node.is("ForInStatement") && !node.is("ForOfStatement") {
        return None;
    }
    let left = node.node("left")?;
    let key = if left.is("VariableDeclaration") {
        key_name_of(
            left.nodes("declarations")
                .first()
                .and_then(|declarator| declarator.node("id")),
        )
    } else {
        None
    }?;
    let right = node.node("right")?;
    let list = key_list_call(right);
    if node.is("ForOfStatement") && list.is_none() {
        return None;
    }
    let source = match list {
        Some(list) => list.list("arguments").first().copied().flatten(),
        None => Some(right),
    };
    Some(KeyLoop {
        key,
        body: node.node("body")?,
        source,
    })
}
