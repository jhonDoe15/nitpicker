//! `worker-loops.mts`: a loop that only an abort signal or a stop flag ends, and a call in it that takes the same
//! input on every pass, such as the claim of the next task.
use super::steady_names::{reads_changing, unsteady_names};
use crate::typescript::rules::effects::tags::words_of;
use crate::typescript::rules::loop_repeats::chains::{chain_start, inputs_so_far, outer_calls};
use crate::typescript::rules::loop_repeats::names::{
    callee_name, descendants, is_consuming_call, is_tested_loop, never,
};
use crate::typescript::rules::loop_repeats::paging::is_open_loop;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::typed::types::Types;
use std::cell::RefCell;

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
const WRAPPERS: [&str; 5] = [
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
    "ChainExpression",
];

fn is_stop_name(name: &str) -> bool {
    let words = words_of(name);
    let Some(last) = words.last() else { return false };
    STOPS.contains(&last.as_str())
        || (STOP_SUFFIXES.contains(&last.as_str()) && words.iter().any(|word| STOPS.contains(&word.as_str())))
}

fn plain(node: Node) -> Node {
    std::iter::successors(Some(node), |inner| {
        inner.node("expression").filter(|_| WRAPPERS.contains(&inner.kind()))
    })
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
    let asked = if test.is("CallExpression") && test.nodes("arguments").is_empty() {
        test.node("callee")
    } else {
        Some(test)
    };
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

fn leaves(statement: Node) -> bool {
    let last = if statement.is("BlockStatement") {
        statement.nodes("body").last().copied()
    } else {
        Some(statement)
    };
    last.is_some_and(|last| matches!(last.kind(), "ReturnStatement" | "BreakStatement" | "ThrowStatement"))
}

fn stops_from_body(lp: Node) -> bool {
    let body = lp.node("body").filter(|body| body.is("BlockStatement"));
    body.is_some_and(|body| {
        body.nodes("body").into_iter().any(|statement| {
            statement.is("IfStatement")
                && statement.node("alternate").is_none()
                && statement.node("consequent").is_some_and(leaves)
                && statement.node("test").is_some_and(tests_only_stop_flags)
        })
    })
}

fn ends_on_stop(lp: Node) -> bool {
    if is_open_loop(lp) {
        stops_from_body(lp)
    } else {
        lp.node("test").is_some_and(tests_only_stop_flags)
    }
}

fn takes_next(node: Node) -> bool {
    let verb = |callee: Node| {
        words_of(&callee_name(Some(callee)))
            .first()
            .is_some_and(|word| TAKING_VERBS.contains(&word.as_str()))
    };
    is_consuming_call(node)
        || node
            .node("callee")
            .is_some_and(|callee| node.is("CallExpression") && verb(callee))
}

fn takes_something_new(types: &RefCell<Types>, call: Node, lp: Node) -> Option<bool> {
    let changing = unsteady_names(types, lp)?;
    let later = outer_calls(call).into_iter().flat_map(inputs_so_far);
    let mut inputs = [chain_start(call)]
        .into_iter()
        .chain(inputs_so_far(call))
        .chain(later)
        .flat_map(|input| descendants(input, never));
    Some(inputs.any(|node| takes_next(node) || node.is("UpdateExpression") || reads_changing(node, &changing)))
}

/// `isWorkerCall`; `None` when the compiler refused.
pub fn is_worker_call(types: &RefCell<Types>, call: Node, lp: Option<Node>) -> Option<bool> {
    let Some(lp) = lp.filter(|lp| is_tested_loop(Some(*lp))) else {
        return Some(false);
    };
    if !ends_on_stop(lp) {
        return Some(false);
    }
    Some(!takes_something_new(types, call, lp)?)
}
