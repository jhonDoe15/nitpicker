//! `copy-forms.mts`: the forms that copy a whole value, and whether the copy is kept past the pass that made it.
use super::{called_member, is_function, member_name};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const COPYING_CALLS: &[&str] = &["Array.from", "structuredClone", "Buffer.from"];
const COPYING_CONSTRUCTORS: &[&str] = &["Map", "Set"];
const STORING_METHODS: &[&str] = &["push", "unshift", "set", "add"];

fn sole_spread(elements: Vec<Option<Node<'_>>>) -> Option<Node<'_>> {
    match elements.as_slice() {
        [Some(first)] if first.is("SpreadElement") => first.node("argument"),
        _ => None,
    }
}

fn dotted_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return callee.name().map(Cow::into_owned);
    }
    let object = callee.node("object").filter(|object| object.is("Identifier"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    (callee.is("MemberExpression") && !callee.flag("computed")).then(|| {
        format!(
            "{}.{}",
            object.name().unwrap_or_default(),
            property.name().unwrap_or_default()
        )
    })
}

fn call_source(node: Node) -> Option<Node> {
    let arguments = node.nodes("arguments");
    let first = arguments.first().copied().filter(|first| !first.is("SpreadElement"))?;
    let copying = node
        .node("callee")
        .and_then(dotted_name)
        .is_some_and(|name| COPYING_CALLS.contains(&name.as_str()));
    (arguments.len() == 1 && copying).then_some(first)
}

fn constructed_source(node: Node) -> Option<Node> {
    let arguments = node.nodes("arguments");
    let callee = node.node("callee").filter(|callee| callee.is("Identifier"))?;
    let copying = callee
        .name()
        .is_some_and(|name| COPYING_CONSTRUCTORS.contains(&name.as_ref()));
    let first = arguments.first().copied().filter(|first| !first.is("SpreadElement"));
    if copying && arguments.len() == 1 { first } else { None }
}

fn called_source(node: Node) -> Option<Node> {
    let member = called_member(node);
    if let Some(member) =
        member.filter(|member| member_name(*member).as_deref() == Some("slice") && node.nodes("arguments").is_empty())
    {
        return member.node("object");
    }
    call_source(node)
}

/// `copiedSource`: the value a literal, constructor or call copies whole.
pub fn copied_source(node: Node) -> Option<Node> {
    match node.kind() {
        "ArrayExpression" => sole_spread(node.list("elements")),
        "ObjectExpression" => sole_spread(node.list("properties")),
        "NewExpression" => constructed_source(node),
        "CallExpression" => called_source(node),
        _ => None,
    }
}

fn is_storing_call(parent: Node, child: Node) -> bool {
    if parent.is("NewExpression") {
        return parent.nodes("arguments").contains(&child);
    }
    if !parent.is("CallExpression") {
        return false;
    }
    let storing = called_member(parent)
        .and_then(member_name)
        .is_some_and(|name| STORING_METHODS.contains(&name.as_str()));
    storing && parent.nodes("arguments").last() == Some(&child)
}

fn stored_value(copy: Node) -> Node {
    let mut current = copy;
    while let Some(property) = current
        .parent()
        .filter(|property| property.is("Property") && property.node("value") == Some(current))
    {
        match property.parent().filter(|object| object.is("ObjectExpression")) {
            Some(object) => current = object,
            None => break,
        }
    }
    current
}

fn stored_by(parent: Node, value: Node, repeat: Node) -> bool {
    if parent.is("AssignmentExpression") {
        return parent.node("right") == Some(value)
            && parent.node("left").is_some_and(|left| left.is("MemberExpression"));
    }
    if parent == repeat && parent.is("ArrowFunctionExpression") {
        return true;
    }
    if parent.is("ReturnStatement") {
        return !repeat.is("ForOfStatement")
            && parent.ancestors().find(|ancestor| is_function(*ancestor)) == Some(repeat);
    }
    is_storing_call(parent, value)
}

/// `isStored`: the copy, or the object literal it sits in, is stored, returned from the callback or handed to a call
/// that keeps it.
pub fn is_stored(copy: Node, repeat: Node) -> bool {
    let value = stored_value(copy);
    value.parent().is_some_and(|parent| stored_by(parent, value, repeat))
}
