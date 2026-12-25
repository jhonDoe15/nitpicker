//! `aligned-lists.mts`: a list mapped from the one it is paired with, and two sequences compared item by item.
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name, some_node};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator, plain, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const MAX_LINKS: usize = 3;

fn maps_over(node: Node, name: &str) -> bool {
    let Some(callee) = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    let object = callee.node("object").filter(|object| object.is("Identifier"));
    object.is_some_and(|object| object.name().as_deref() == Some(name)) && member_name(callee).as_deref() == Some("map")
}

pub fn is_mapped_from<'s>(scopes: &Scopes<'_, 's>, list: Node<'s>, source: Node<'s>, depth: usize) -> bool {
    let (value, origin) = (plain(list), plain(source));
    let Some(name) = origin
        .name()
        .filter(|_| value.is("Identifier") && origin.is("Identifier"))
    else {
        return false;
    };
    let declarator = first_def(scopes, value)
        .map(|definition| definition.node)
        .filter(|declarator| is_const_declarator(*declarator));
    let Some(init) = declarator.and_then(|declarator| declarator.node("init")) else {
        return false;
    };
    some_node(init, &mut |child| maps_over(child, &name))
        || (depth < MAX_LINKS
            && some_node(init, &mut |child| {
                child.is("Identifier") && is_mapped_from(scopes, child, origin, depth + 1)
            }))
}

fn is_element_equality(text: &str, callback: Node, other: &str) -> bool {
    let body = callback
        .node("body")
        .filter(|body| is_function(callback) && body.is("BinaryExpression"));
    let Some(body) = body.filter(|body| body.text("operator").as_deref() == Some("===")) else {
        return false;
    };
    let (Some(left), Some(right)) = (body.node("left"), body.node("right")) else {
        return false;
    };
    let params = callback.nodes("params");
    let Some(element) = params.first().map(|param| text_of(text, *param)) else {
        return false;
    };
    let index = params.get(1).map_or("", |param| text_of(text, *param));
    let sides = [text_of(text, left), text_of(text, right)];
    let read = format!("{other}[{index}]");
    sides.contains(&element) && sides.contains(&read.as_str())
}

pub fn is_sequence_equality(text: &str, call: Node, other: Node) -> bool {
    let Some(member) = called_member(call).filter(|member| member_name(*member).as_deref() == Some("every")) else {
        return false;
    };
    let Some(callback) = call.nodes("arguments").first().copied() else {
        return false;
    };
    let guard = call.parent().filter(|guard| {
        guard.is("LogicalExpression")
            && guard.text("operator").as_deref() == Some("&&")
            && guard.node("right") == Some(call)
    });
    let Some(test) = guard
        .and_then(|guard| guard.node("left"))
        .filter(|test| test.is("BinaryExpression") && test.text("operator").as_deref() == Some("==="))
    else {
        return false;
    };
    let (Some(object), Some(left), Some(right)) = (member.node("object"), test.node("left"), test.node("right")) else {
        return false;
    };
    let other = text_of(text, other);
    let lengths = [format!("{}.length", text_of(text, object)), format!("{other}.length")];
    let sides = [text_of(text, left), text_of(text, right)];
    sides.iter().all(|side| lengths.iter().any(|length| length == side))
        && sides[0] != sides[1]
        && is_element_equality(text, callback, other)
}
