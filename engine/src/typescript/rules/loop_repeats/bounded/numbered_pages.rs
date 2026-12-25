//! `numbered-pages.mts`: a loop that raises a page number by one, reads the page at that offset and ends on the size
//! of what it read.
use super::page_reads::{page_offsets, page_sizes, result_target};
use super::pass_changes::pass_nodes;
use crate::typescript::rules::loop_repeats::chains::chain_arguments;
use crate::typescript::rules::loop_repeats::followed::last_rows::{member_root, starts_after_last_row};
use crate::typescript::rules::loop_repeats::followed::picked_items::{declared_bindings, takes_picked};
use crate::typescript::rules::loop_repeats::names::{
    callee_name, descendants, is_function, name_of, pattern_names, referenced_names,
};
use crate::typescript::rules::loop_repeats::paging::{
    is_arithmetic_self_update, is_counter_step, is_identifier_assignment, names_in,
};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::retry_loops::exits_loop;
use std::collections::HashSet;

fn identifier_name(node: Option<Node>) -> Option<String> {
    name_of(node.filter(|node| node.is("Identifier")))
}

fn has_operator(node: Node, operators: &[&str]) -> bool {
    node.text("operator").is_some_and(|operator| operators.contains(&operator.as_ref()))
}

fn number(node: Option<Node>) -> Option<f64> {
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
    let raises = if right.is("BinaryExpression") { has_operator(right, &["+"]) } else { has_operator(node, &["+="]) };
    raises.then(|| name_of(node.node("left"))).flatten()
}

fn declared_value<'v>(node: Node<'v>, nodes: &[Node<'v>]) -> Node<'v> {
    let Some(name) = identifier_name(Some(node)) else { return node };
    let declarator = nodes
        .iter()
        .find(|each| each.is("VariableDeclarator") && identifier_name(each.node("id")).as_ref() == Some(&name));
    declarator.and_then(|declarator| declarator.node("init")).unwrap_or(node)
}

fn is_page_number(node: Option<Node>, counters: &HashSet<String>) -> bool {
    let shifted = node.filter(|node| {
        node.is("BinaryExpression") && has_operator(*node, &["+", "-"]) && number(node.node("right")).is_some()
    });
    let read = shifted.map_or(node, |node| node.node("left"));
    identifier_name(read).is_some_and(|name| counters.contains(&name))
}

fn picks_by_number(call: Node, nodes: &[Node], counters: &HashSet<String>) -> bool {
    takes_picked(&chain_arguments(call), &declared_bindings(nodes), &|node| {
        node.is("MemberExpression") && node.flag("computed") && is_page_number(node.node("property"), counters)
    })
}

fn is_page_offset<'v>(offset: Node<'v>, nodes: &[Node<'v>], counters: &HashSet<String>) -> bool {
    let value = declared_value(offset, nodes);
    if value.is("BinaryExpression") && has_operator(value, &["*"]) {
        return is_page_number(value.node("left"), counters) || is_page_number(value.node("right"), counters);
    }
    is_page_number(Some(value), counters)
}

fn measured_root(length: Node) -> Node {
    let found = member_root(length);
    found.node("left").filter(|_| found.is("LogicalExpression")).map_or(found, member_root)
}

fn measures(value: Node, names: &[String]) -> bool {
    let mut lengths = descendants(value, is_function)
        .into_iter()
        .filter(|node| node.is("MemberExpression") && callee_name(Some(*node)) == "length");
    lengths.any(|length| name_of(Some(measured_root(length))).is_some_and(|name| names.contains(&name)))
}

fn assigns_flag(node: Node, flags: &HashSet<String>) -> bool {
    is_identifier_assignment(node) && name_of(node.node("left")).is_some_and(|name| flags.contains(&name))
}

/// `withParts`: the names of the page, and those declared from it.
fn with_parts(page: &[String], nodes: &[Node]) -> Vec<String> {
    let parts = nodes.iter().filter(|node| {
        let read = node.node("init").filter(|_| node.is("VariableDeclarator")).map(names_in);
        read.is_some_and(|read| page.iter().any(|name| read.contains(name)))
    });
    page.iter().cloned().chain(parts.flat_map(|declarator| pattern_names(declarator.node("id")))).collect()
}

fn size_ends_loop(lp: Node, nodes: &[Node], names: &[String]) -> bool {
    let measured = nodes
        .iter()
        .filter(|node| node.is("VariableDeclarator") && node.node("init").is_some_and(|init| measures(init, names)));
    let sizes: Vec<String> = measured.flat_map(|declarator| pattern_names(declarator.node("id"))).collect();
    let reads_size = |value: Node| {
        let read = referenced_names(value);
        measures(value, names) || sizes.iter().any(|size| read.contains(size))
    };
    let test = lp.node("test");
    let flags = test.map(referenced_names).unwrap_or_default();
    let ends_loop = |branch: Node| {
        exits_loop(branch) || descendants(branch, is_function).into_iter().any(|node| assigns_flag(node, &flags))
    };
    test.is_some_and(reads_size)
        || nodes.iter().any(|node| {
            if node.is("IfStatement") {
                let mut branches = node.node("consequent").into_iter().chain(node.node("alternate"));
                return node.node("test").is_some_and(reads_size) && branches.any(ends_loop);
            }
            assigns_flag(*node, &flags) && node.node("right").is_some_and(reads_size)
        })
}

/// `numberedPageNames`: the names the page is bound to, none when the call does not read a numbered page.
pub fn numbered_page_names(call: Node, lp: Node) -> Vec<String> {
    let Some(target) = result_target(call) else { return Vec::new() };
    let (offsets, sizes) = (page_offsets(call), page_sizes(call));
    if offsets.is_empty() && sizes.is_empty() {
        return Vec::new();
    }
    let (nodes, names) = (pass_nodes(lp), pattern_names(Some(target)));
    let single = sizes.iter().any(|size| number(Some(*size)) == Some(1.0));
    let rows = with_parts(&names, &nodes);
    let counters: HashSet<String> = nodes.iter().filter_map(|node| raised_name(*node)).collect();
    let numbered = offsets.into_iter().any(|offset| is_page_offset(offset, &nodes, &counters))
        && !picks_by_number(call, &nodes, &counters);
    let walks = !single
        && (numbered || (!sizes.is_empty() && starts_after_last_row(call, &rows, &nodes)))
        && size_ends_loop(lp, &nodes, &rows);
    if walks { names } else { Vec::new() }
}
