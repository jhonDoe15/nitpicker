//! `counted-pages.mts`: a loop that raises a page number up to a count it knows first, and reads the page at the
//! number times the page size.
use super::page_numbers::{counters_of, declared_value, has_operator, identifier_name, is_page_number, is_same_amount};
use crate::typescript::rules::loop_repeats::bounded::page_reads::{page_offsets, page_sizes};
use crate::typescript::rules::loop_repeats::bounded::pass_changes::{target_names, written_target};
use crate::typescript::rules::loop_repeats::chains::chain_arguments;
use crate::typescript::rules::loop_repeats::followed::last_rows::member_root;
use crate::typescript::rules::loop_repeats::names::{
    descendants, is_consuming_call, is_function, name_of, never, pattern_names, referenced_names,
};
use crate::typescript::rules::loop_repeats::paging::is_reference;
use crate::typescript::rules::support::nodes::number_value;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

fn changed_names(nodes: &[Node]) -> HashSet<String> {
    nodes
        .iter()
        .flat_map(|node| {
            if node.is("VariableDeclarator") {
                return pattern_names(node.node("id"));
            }
            written_target(*node)
                .map(|target| target_names(Some(target)))
                .unwrap_or_default()
        })
        .collect()
}

fn is_steady_bound(bound: Node, nodes: &[Node]) -> bool {
    let changed = changed_names(nodes);
    let mut calls = descendants(bound, is_function)
        .into_iter()
        .filter(|node| node.is("CallExpression"));
    calls.all(|call| {
        call.node("callee")
            .is_some_and(|callee| name_of(Some(member_root(callee))).as_deref() == Some("Math"))
    }) && referenced_names(bound).iter().all(|name| !changed.contains(name))
}

fn tests_count(lp: Node, nodes: &[Node], counters: &HashSet<String>) -> bool {
    let Some(test) = lp.node("test").filter(|test| test.is("BinaryExpression")) else {
        return false;
    };
    let (Some(left), Some(right)) = (test.node("left"), test.node("right")) else {
        return false;
    };
    let (counter, bound) = if has_operator(test, &["<", "<="]) {
        (left, right)
    } else if has_operator(test, &[">", ">="]) {
        (right, left)
    } else {
        return false;
    };
    identifier_name(Some(counter)).is_some_and(|name| counters.contains(&name)) && is_steady_bound(bound, nodes)
}

fn is_product_of_page(value: Node, counters: &HashSet<String>, sizes: &[Node]) -> bool {
    if !value.is("BinaryExpression") || !has_operator(value, &["*"]) {
        return false;
    }
    let (Some(left), Some(right)) = (value.node("left"), value.node("right")) else {
        return false;
    };
    [(left, right), (right, left)].into_iter().any(|(page, size)| {
        is_page_number(Some(page), counters) && sizes.iter().any(|each| is_same_amount(*each, size))
    })
}

/// `isCountedPage`.
pub fn is_counted_page<'v>(call: Node<'v>, lp: Node<'v>, nodes: &[Node<'v>]) -> bool {
    let counters = counters_of(lp, nodes);
    if !tests_count(lp, nodes, &counters) {
        return false;
    }
    let sizes = page_sizes(call);
    let offsets: Vec<Node> = page_offsets(call)
        .into_iter()
        .filter(|offset| is_product_of_page(declared_value(*offset, nodes), &counters, &sizes))
        .collect();
    if offsets.is_empty() || sizes.iter().any(|size| number_value(Some(*size)) == Some(1.0)) {
        return false;
    }
    let values: Vec<Node> = offsets
        .iter()
        .flat_map(|offset| [*offset, declared_value(*offset, nodes)])
        .collect();
    let changed = changed_names(nodes);
    let mut inputs = chain_arguments(call)
        .into_iter()
        .flat_map(|argument| descendants(argument, never));
    !inputs.any(|node| {
        let read = is_reference(node) && name_of(Some(node)).is_some_and(|name| changed.contains(&name));
        !values.iter().any(|value| value.contains(node)) && (is_consuming_call(node) || read)
    })
}
