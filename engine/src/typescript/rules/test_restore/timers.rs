//! `calleeTimerChange`: whether a callee node switches fake timers off, and for which clock.
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_runtime::runner_apis::{Apis, Called, member_name};

fn is_off(kind: &str, method: &str) -> bool {
    match kind {
        "vitest" | "jest" => method == "useRealTimers",
        "node" => method == "reset",
        "sinon" => method == "restore",
        "clock" => matches!(method, "restore" | "uninstall"),
        _ => false,
    }
}

fn node_timer_method(apis: &Apis, callee: Node) -> Option<String> {
    let timers = callee.node("object").filter(|_| callee.is("MemberExpression"))?;
    let is_timers = timers.is("MemberExpression") && member_name(timers).as_deref() == Some("timers");
    let owned = timers.node("object").and_then(|object| apis.kind_of_object(object)) == Some("node");
    if is_timers && owned { member_name(callee) } else { None }
}

/// The clock whose fake timers a callee restores, when it does: `vi.useRealTimers`, `clock.restore`, `mock.timers.reset`.
pub fn restored_clock(apis: &Apis, callee: Node) -> Option<&'static str> {
    let called = match node_timer_method(apis, callee) {
        Some(method) => Called {
            kind: Some("node"),
            method: Some(method),
        },
        None => apis.called(callee)?,
    };
    let (kind, method) = (called.kind?, called.method?);
    if !is_off(kind, &method) {
        return None;
    }
    Some(if kind == "clock" { "sinon" } else { kind })
}
