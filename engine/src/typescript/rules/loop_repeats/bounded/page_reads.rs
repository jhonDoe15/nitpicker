//! `page-reads.mts`: the offset and the page size a query chain takes, and what its result is bound to.
use crate::typescript::rules::loop_repeats::chains::{chain_arguments, chain_top, inner_calls, outer_calls};
use crate::typescript::rules::loop_repeats::names::{callee_name, descendants, is_function, name_of};
use crate::typescript::rules::support::view::Node;

const PAGE_KEYS: [&str; 8] = [
    "take",
    "limit",
    "batchSize",
    "pageSize",
    "perPage",
    "per_page",
    "first",
    "size",
];
const PAGE_METHODS: [&str; 3] = ["take", "limit", "top"];
const OFFSET_KEYS: [&str; 3] = ["skip", "offset", "page"];
const OFFSET_METHODS: [&str; 3] = ["skip", "offset", "range"];

fn option_values<'v>(call: Node<'v>, keys: &[&str]) -> Vec<Node<'v>> {
    let properties = chain_arguments(call)
        .into_iter()
        .flat_map(|argument| descendants(argument, is_function))
        .filter(|node| node.is("Property") && !node.flag("computed"));
    properties
        .filter(|property| name_of(property.node("key")).is_some_and(|key| keys.contains(&key.as_str())))
        .filter_map(|property| property.node("value"))
        .collect()
}

fn step_values<'v>(calls: Vec<Node<'v>>, methods: &[&str]) -> Vec<Node<'v>> {
    let steps = calls.into_iter().filter(|call| {
        let callee = call
            .node("callee")
            .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"));
        callee.is_some_and(|callee| methods.contains(&callee_name(Some(callee)).as_str()))
    });
    steps
        .filter_map(|call| call.nodes("arguments").first().copied())
        .collect()
}

fn chain_calls(call: Node) -> Vec<Node> {
    inner_calls(call)
        .into_iter()
        .chain([call])
        .chain(outer_calls(call))
        .collect()
}

pub fn page_offsets(call: Node) -> Vec<Node> {
    let mut values = option_values(call, &OFFSET_KEYS);
    values.extend(step_values(chain_calls(call), &OFFSET_METHODS));
    values
}

pub fn page_sizes(call: Node) -> Vec<Node> {
    let mut values = option_values(call, &PAGE_KEYS);
    values.extend(step_values(chain_calls(call), &PAGE_METHODS));
    values
}

pub fn takes_page(call: Node) -> bool {
    !step_values(outer_calls(call), &PAGE_METHODS).is_empty() || !option_values(call, &PAGE_KEYS).is_empty()
}

/// `resultTarget`: what the chain's (awaited) result is declared as or assigned to.
pub fn result_target(call: Node) -> Option<Node> {
    let top = chain_top(call);
    let value = top
        .parent()
        .filter(|parent| parent.is("AwaitExpression"))
        .unwrap_or(top);
    let holder = value.parent()?;
    if holder.is("VariableDeclarator") && holder.node("init") == Some(value) {
        return holder.node("id");
    }
    holder.node("left").filter(|_| holder.is("AssignmentExpression"))
}
