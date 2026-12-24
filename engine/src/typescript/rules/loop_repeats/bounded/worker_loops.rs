//! `worker-loops.mts`: a loop that only an abort signal or a stop flag ends, and a call in it that takes the same
//! input on every pass, such as the claim of the next task.
use super::pass_changes::{changing_names, pass_nodes};
use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::effects::tags::words_of;
use crate::typescript::rules::loop_repeats::chains::{chain_start, inputs_so_far, outer_calls};
use crate::typescript::rules::loop_repeats::names::{
    callee_name, descendants, is_consuming_call, is_tested_loop, name_of, never, pattern_names,
};
use crate::typescript::rules::loop_repeats::paging::is_reference;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::typed::types::Types;
use std::cell::RefCell;
use std::collections::HashSet;

const STOPS: [&str; 28] = [
    "abort",
    "aborted",
    "aborting",
    "stop",
    "stopped",
    "stopping",
    "cancel",
    "cancelled",
    "canceled",
    "close",
    "closed",
    "closing",
    "shutdown",
    "shutting",
    "shut",
    "terminate",
    "terminated",
    "terminating",
    "destroyed",
    "disposed",
    "exit",
    "exiting",
    "quit",
    "running",
    "run",
    "active",
    "alive",
    "started",
];
const STOP_SUFFIXES: [&str; 4] = ["requested", "down", "signaled", "signalled"];
const TAKING_VERBS: [&str; 6] = ["next", "take", "pop", "shift", "dequeue", "poll"];
const WRAPPERS: [&str; 5] =
    ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression", "TSTypeAssertion", "ChainExpression"];

fn is_stop_name(name: &str) -> bool {
    let words = words_of(name);
    let Some(last) = words.last() else { return false };
    STOPS.contains(&last.as_str())
        || (STOP_SUFFIXES.contains(&last.as_str()) && words.iter().any(|word| STOPS.contains(&word.as_str())))
}

fn plain(node: Node) -> Node {
    std::iter::successors(Some(node), |inner| inner.node("expression").filter(|_| WRAPPERS.contains(&inner.kind())))
        .last()
        .unwrap_or(node)
}

fn tested_parts(test: Node) -> Vec<Node> {
    let test = plain(test);
    let operator = test.text("operator").unwrap_or_default();
    match test.kind() {
        "LogicalExpression" => test.node("left").into_iter().chain(test.node("right")).collect(),
        "UnaryExpression" if operator == "!" => test.node("argument").into_iter().collect(),
        "BinaryExpression" if matches!(operator.as_ref(), "===" | "!==" | "==" | "!=") => {
            let boolean = test
                .node("right")
                .is_some_and(|right| right.is("Literal") && matches!(right.get("value"), Value::Bool(_)));
            test.node("left").into_iter().filter(|_| boolean).collect()
        }
        _ => Vec::new(),
    }
}

fn is_stop_flag(test: Node) -> bool {
    let test = plain(test);
    let asked =
        if test.is("CallExpression") && test.nodes("arguments").is_empty() { test.node("callee") } else { Some(test) };
    is_stop_name(&callee_name(asked))
}

fn tests_only_stop_flags(test: Node) -> bool {
    let mut pending = vec![test];
    while let Some(part) = pending.pop() {
        let parts = tested_parts(part);
        if parts.is_empty() && !is_stop_flag(part) {
            return false;
        }
        pending.extend(parts);
    }
    true
}

fn reads_clock(init: Node) -> bool {
    let callee = init.node("callee");
    if init.is("NewExpression") {
        return callee_name(callee) == "Date" && init.nodes("arguments").is_empty();
    }
    let member = callee.filter(|callee| init.is("CallExpression") && callee.is("MemberExpression"));
    member.is_some_and(|member| {
        matches!(callee_name(member.node("object")).as_str(), "Date" | "performance")
            && callee_name(Some(member)) == "now"
    })
}

fn takes_next(node: Node) -> bool {
    let verb = |callee: Node| {
        words_of(&callee_name(Some(callee))).first().is_some_and(|word| TAKING_VERBS.contains(&word.as_str()))
    };
    is_consuming_call(node) || node.node("callee").is_some_and(|callee| node.is("CallExpression") && verb(callee))
}

fn takes_something_new(types: &RefCell<Types>, call: Node, lp: Node) -> Option<bool> {
    let clocks: HashSet<String> = pass_nodes(lp)
        .into_iter()
        .filter(|node| node.is("VariableDeclarator") && node.node("init").is_some_and(reads_clock))
        .flat_map(|declarator| pattern_names(declarator.node("id")))
        .collect();
    let changing = changing_names(types, &Site::Loop(lp))?;
    let later = outer_calls(call).into_iter().flat_map(inputs_so_far);
    let mut inputs = [chain_start(call)]
        .into_iter()
        .chain(inputs_so_far(call))
        .chain(later)
        .flat_map(|input| descendants(input, never));
    Some(inputs.any(|node| {
        let name = if is_reference(node) {
            name_of(Some(node)).unwrap_or_default()
        } else if node.is("Identifier") {
            String::new()
        } else {
            callee_name(Some(node))
        };
        takes_next(node) || node.is("UpdateExpression") || (changing.contains(&name) && !clocks.contains(&name))
    }))
}

/// `isWorkerCall`; `None` when the compiler refused.
pub fn is_worker_call(types: &RefCell<Types>, call: Node, lp: Option<Node>) -> Option<bool> {
    let Some(lp) = lp.filter(|lp| is_tested_loop(Some(*lp))) else { return Some(false) };
    if !lp.node("test").is_some_and(tests_only_stop_flags) {
        return Some(false);
    }
    Some(!takes_something_new(types, call, lp)?)
}
