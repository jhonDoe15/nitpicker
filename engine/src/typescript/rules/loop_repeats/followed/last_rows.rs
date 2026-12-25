//! `last-rows.mts`: a query that starts after the last row of the page before it.
use super::picked_items::{assigned_bindings, declared_bindings, picks_item, takes_picked};
use crate::typescript::rules::loop_repeats::chains::chain_arguments;
use crate::typescript::rules::loop_repeats::names::{callee_name, name_of};
use crate::typescript::rules::loop_repeats::paging::names_in;
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashSet;

const LAST_METHODS: [&str; 2] = ["at", "slice"];

fn is_one(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("Literal") && node.get("value") == Value::Number(1.0))
}

fn has_minus(node: Node) -> bool {
    node.text("operator").as_deref() == Some("-")
}

fn is_minus_one(node: Node) -> bool {
    node.is("UnaryExpression") && has_minus(node) && is_one(node.node("argument"))
}

fn is_last_index(node: Node) -> bool {
    node.is("BinaryExpression")
        && has_minus(node)
        && is_one(node.node("right"))
        && callee_name(node.node("left")) == "length"
}

/// `memberRoot`: what the first member of a chain of members is read from.
pub fn member_root(start: Node) -> Node {
    std::iter::successors(Some(start), |node| {
        node.node("object").filter(|_| node.is("MemberExpression"))
    })
    .last()
    .unwrap_or(start)
}

fn reads_rows(node: Node, rows: &[String]) -> bool {
    name_of(Some(member_root(node))).is_some_and(|name| rows.contains(&name))
}

fn is_last_of_call(call: Node, rows: &[String]) -> bool {
    let (callee, given) = (call.node("callee"), call.nodes("arguments"));
    let name = callee_name(callee);
    if name.to_lowercase().starts_with("last") {
        return given.into_iter().any(|argument| reads_rows(argument, rows));
    }
    let object = callee
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("object"));
    LAST_METHODS.contains(&name.as_str())
        && given.first().is_some_and(|first| is_minus_one(*first))
        && object.is_some_and(|object| reads_rows(object, rows))
}

fn is_last_row(node: Node, rows: &[String]) -> bool {
    if node.is("CallExpression") {
        return is_last_of_call(node, rows);
    }
    node.is("MemberExpression")
        && node.flag("computed")
        && node.node("property").is_some_and(is_last_index)
        && node.node("object").is_some_and(|object| reads_rows(object, rows))
}

/// `startsAfterLastRow`; `rows` are the names of the page and its parts.
pub fn starts_after_last_row(call: Node, rows: &[String], nodes: &[Node]) -> bool {
    let inputs = chain_arguments(call);
    let declared = declared_bindings(nodes);
    let read: HashSet<String> = inputs.iter().flat_map(|input| names_in(*input)).collect();
    !takes_picked(&inputs, &declared, &picks_item)
        && assigned_bindings(nodes)
            .into_iter()
            .filter(|(target, _)| name_of(Some(*target)).is_some_and(|name| read.contains(&name)))
            .any(|(_, value)| takes_picked(&[value], &declared, &|node| is_last_row(node, rows)))
}
