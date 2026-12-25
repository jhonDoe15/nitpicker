//! `page-numbers.mts`: the names a loop raises by one, and the offsets made from them.
use crate::typescript::rules::loop_repeats::chains::chain_arguments;
use crate::typescript::rules::loop_repeats::followed::picked_items::{declared_bindings, takes_picked};
use crate::typescript::rules::loop_repeats::names::name_of;
use crate::typescript::rules::loop_repeats::paging::{
    is_arithmetic_self_update, is_counter_step, is_identifier_assignment,
};
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashSet;

pub fn identifier_name(node: Option<Node>) -> Option<String> {
    name_of(node.filter(|node| node.is("Identifier")))
}

pub fn has_operator(node: Node, operators: &[&str]) -> bool {
    node.text("operator")
        .is_some_and(|operator| operators.contains(&operator.as_ref()))
}

pub fn number(node: Option<Node>) -> Option<f64> {
    match node.filter(|node| node.is("Literal"))?.get("value") {
        Value::Number(value) => Some(value),
        _ => None,
    }
}

fn raised_name(node: Node) -> Option<String> {
    if node.is("UpdateExpression") {
        return identifier_name(node.node("argument")).filter(|_| has_operator(node, &["++"]));
    }
    if !is_identifier_assignment(node) || !is_arithmetic_self_update(node) || !is_counter_step(node) {
        return None;
    }
    let right = node.node("right")?;
    let raises = if right.is("BinaryExpression") {
        has_operator(right, &["+"])
    } else {
        has_operator(node, &["+="])
    };
    raises.then(|| name_of(node.node("left"))).flatten()
}

pub fn declared_value<'v>(node: Node<'v>, nodes: &[Node<'v>]) -> Node<'v> {
    let Some(name) = identifier_name(Some(node)) else {
        return node;
    };
    let declarator = nodes
        .iter()
        .find(|each| each.is("VariableDeclarator") && identifier_name(each.node("id")).as_ref() == Some(&name));
    declarator
        .and_then(|declarator| declarator.node("init"))
        .unwrap_or(node)
}

pub fn is_page_number(node: Option<Node>, counters: &HashSet<String>) -> bool {
    let shifted = node.filter(|node| {
        node.is("BinaryExpression") && has_operator(*node, &["+", "-"]) && number(node.node("right")).is_some()
    });
    let read = shifted.map_or(node, |node| node.node("left"));
    identifier_name(read).is_some_and(|name| counters.contains(&name))
}

pub fn counters_of(lp: Node, nodes: &[Node]) -> HashSet<String> {
    let update = lp.node("update").filter(|_| lp.is("ForStatement"));
    nodes.iter().copied().chain(update).filter_map(raised_name).collect()
}

pub fn picks_by_number(call: Node, nodes: &[Node], counters: &HashSet<String>, advanced: &HashSet<String>) -> bool {
    let counters: HashSet<String> = counters.union(advanced).cloned().collect();
    takes_picked(&chain_arguments(call), &declared_bindings(nodes), &|node| {
        node.is("MemberExpression") && node.flag("computed") && is_page_number(node.node("property"), &counters)
    })
}

pub fn is_page_offset<'v>(offset: Node<'v>, nodes: &[Node<'v>], counters: &HashSet<String>) -> bool {
    let value = declared_value(offset, nodes);
    if value.is("BinaryExpression") && has_operator(value, &["*"]) {
        return is_page_number(value.node("left"), counters) || is_page_number(value.node("right"), counters);
    }
    is_page_number(Some(value), counters)
}

pub fn is_same_amount(one: Node, other: Node) -> bool {
    match identifier_name(Some(one)) {
        Some(name) => identifier_name(Some(other)) == Some(name),
        None => number(Some(one)).is_some_and(|value| number(Some(other)) == Some(value)),
    }
}
