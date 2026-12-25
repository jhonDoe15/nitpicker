//! `cursor-holders.mts`: a loop that keeps its cursor in a field of an object and ends on that object.
use super::last_rows::member_root;
use super::picked_items::{declared_bindings, picks_item, takes_picked};
use crate::typescript::rules::loop_repeats::names::{callee_name, descendants, is_function, is_tested_loop, name_of};
use crate::typescript::rules::loop_repeats::paging::{
    CURSOR, arguments_of, derives_from, nodes_per_pass, result_names,
};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::writes::retry_loops::exits_loop;
use std::collections::HashSet;

fn holder_name(node: Node) -> Option<String> {
    let root = member_root(node);
    if root.is("ThisExpression") {
        Some("this".to_string())
    } else {
        name_of(Some(root))
    }
}

fn members(node: Node) -> impl Iterator<Item = Node> {
    descendants(node, is_function)
        .into_iter()
        .filter(|node| node.is("MemberExpression"))
}

fn cursor_holders(call: Node) -> HashSet<String> {
    let read = arguments_of(call).into_iter().flat_map(members);
    read.filter(|member| CURSOR.is_match(&callee_name(Some(*member))))
        .filter_map(holder_name)
        .collect()
}

fn ends_on_holder(lp: Node, nodes: &[Node], holder: &str) -> bool {
    let leaving = nodes
        .iter()
        .filter(|node| node.is("IfStatement") && node.node("consequent").is_some_and(exits_loop));
    let mut tests = leaving.filter_map(|branch| branch.node("test")).chain(lp.node("test"));
    tests.any(|test| members(test).any(|member| holder_name(member).as_deref() == Some(holder)))
}

/// `valuesGiven`: what the node assigns to a field of the holder, or gives to one of its methods.
fn values_given<'v>(node: Node<'v>, holder: &str) -> Vec<Node<'v>> {
    let is_field = |member: Option<Node>| {
        member.is_some_and(|member| member.is("MemberExpression") && holder_name(member).as_deref() == Some(holder))
    };
    if node.is("AssignmentExpression") {
        return node
            .node("right")
            .into_iter()
            .filter(|_| is_field(node.node("left")))
            .collect();
    }
    let callee = node.node("callee").filter(|_| node.is("CallExpression"));
    let nested = callee
        .and_then(|callee| callee.node("object"))
        .is_some_and(|object| object.is("MemberExpression"));
    if is_field(callee) && !nested {
        node.nodes("arguments")
    } else {
        Vec::new()
    }
}

pub fn follows_held_cursor(call: Node, lp: Option<Node>) -> bool {
    let Some(lp) = lp.filter(|lp| is_tested_loop(Some(*lp))) else {
        return false;
    };
    let holders = cursor_holders(call);
    if holders.is_empty() {
        return false;
    }
    let nodes = nodes_per_pass(call, lp);
    let names = result_names(call, &nodes);
    let moves = |holder: &String| {
        let mut given = nodes.iter().flat_map(|node| values_given(*node, holder));
        given.any(|value| derives_from(value, call, &names))
    };
    holders
        .iter()
        .any(|holder| ends_on_holder(lp, &nodes, holder) && moves(holder))
        && !takes_picked(&arguments_of(call), &declared_bindings(&nodes), &picks_item)
}
