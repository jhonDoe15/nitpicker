//! `numbered-pages.mts`: a loop that raises a page number by one, reads the page at that offset and ends on the size
//! of what it read.
use super::counted::counted_pages::is_counted_page;
use super::counted::page_numbers::{
    counters_of, has_operator, identifier_name, is_page_offset, is_same_amount, picks_by_number,
};
use super::page_reads::{page_offsets, page_sizes, result_target};
use super::pass_changes::pass_nodes;
use crate::typescript::rules::loop_repeats::followed::last_rows::{member_root, starts_after_last_row};
use crate::typescript::rules::loop_repeats::names::{
    callee_name, descendants, is_function, name_of, pattern_names, referenced_names,
};
use crate::typescript::rules::loop_repeats::paging::{is_arithmetic_self_update, is_identifier_assignment, names_in};
use crate::typescript::rules::support::nodes::number_value;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::writes::retry_loops::exits_loop;
use std::collections::HashSet;

fn measured_root(length: Node) -> Node {
    let found = member_root(length);
    found
        .node("left")
        .filter(|_| found.is("LogicalExpression"))
        .map_or(found, member_root)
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
        let read = node
            .node("init")
            .filter(|_| node.is("VariableDeclarator"))
            .map(names_in);
        read.is_some_and(|read| page.iter().any(|name| read.contains(name)))
    });
    page.iter()
        .cloned()
        .chain(parts.flat_map(|declarator| pattern_names(declarator.node("id"))))
        .collect()
}

fn size_ends_loop(lp: Node, nodes: &[Node], names: &[String]) -> bool {
    let measured = nodes
        .iter()
        .filter(|node| node.is("VariableDeclarator") && node.node("init").is_some_and(|init| measures(init, names)));
    let sizes: Vec<String> = measured
        .flat_map(|declarator| pattern_names(declarator.node("id")))
        .collect();
    let reads_size = |value: Node| {
        let read = referenced_names(value);
        measures(value, names) || sizes.iter().any(|size| read.contains(size))
    };
    let test = lp.node("test");
    let flags = test.map(referenced_names).unwrap_or_default();
    let ends_loop = |branch: Node| {
        exits_loop(branch)
            || descendants(branch, is_function)
                .into_iter()
                .any(|node| assigns_flag(node, &flags))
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

/// The name an assignment moves by the length of the page or by its size.
fn advanced_by(node: Node, rows: &[String], sizes: &[Node]) -> Option<String> {
    if !is_identifier_assignment(node) || !is_arithmetic_self_update(node) {
        return None;
    }
    let name = name_of(node.node("left"))?;
    let right = node.node("right")?;
    let step = if has_operator(node, &["+="]) {
        right
    } else {
        let sum = right.is("BinaryExpression") && has_operator(right, &["+"]);
        right
            .node("right")
            .filter(|_| sum && identifier_name(right.node("left")).as_ref() == Some(&name))?
    };
    let measured = step.is("MemberExpression")
        && callee_name(Some(step)) == "length"
        && name_of(Some(measured_root(step))).is_some_and(|root| rows.contains(&root));
    (measured || sizes.iter().any(|size| is_same_amount(*size, step))).then_some(name)
}

fn advanced_names(call: Node, rows: &[String], nodes: &[Node]) -> HashSet<String> {
    let sizes = page_sizes(call);
    nodes
        .iter()
        .filter_map(|node| advanced_by(*node, rows, &sizes))
        .collect()
}

/// `numberedPageNames`: the names the page is bound to, none when the call does not read a numbered page.
pub fn numbered_page_names(call: Node, lp: Node) -> Vec<String> {
    let Some(target) = result_target(call) else {
        return Vec::new();
    };
    let (offsets, sizes) = (page_offsets(call), page_sizes(call));
    if offsets.is_empty() && sizes.is_empty() {
        return Vec::new();
    }
    let (nodes, names) = (pass_nodes(lp), pattern_names(Some(target)));
    let single = sizes.iter().any(|size| number_value(Some(*size)) == Some(1.0));
    let rows = with_parts(&names, &nodes);
    let counters = counters_of(lp, &nodes);
    let advanced = advanced_names(call, &rows, &nodes);
    let numbered = offsets.into_iter().any(|offset| {
        is_page_offset(offset, &nodes, &counters)
            || identifier_name(Some(offset)).is_some_and(|name| advanced.contains(&name))
    }) && !picks_by_number(call, &nodes, &counters, &advanced);
    let walks = !single
        && (numbered || (!sizes.is_empty() && starts_after_last_row(call, &rows, &nodes)))
        && (size_ends_loop(lp, &nodes, &rows) || is_counted_page(call, lp, &nodes));
    if walks { names } else { Vec::new() }
}
