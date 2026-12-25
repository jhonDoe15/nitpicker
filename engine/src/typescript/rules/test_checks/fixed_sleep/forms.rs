//! The blind waits written without `await new Promise`: a helper that returns the timer, a timer joined, kept or
//! returned, a timer that asserts, and the sleep of a library.
use super::flow::{chained, handed_over, polled, references_of, waited};
use super::numbers::constant_number;
use super::waits::{is_promise_executor_sleep, is_set_timeout, is_tick_flush};
use crate::typescript::rules::security_values::{defs, is_function_node};
use crate::typescript::rules::support::nodes::{declared_function_name, is_identifier_in};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::rules::test_assertions::unowned_async::nodes::{ModuleBindings, property_name};
use crate::typescript::rules::test_quality::test_calls::{
    enclosing_function, is_test_function_chain, resolve_function,
};
use regex::Regex;
use std::sync::LazyLock;

static LIBRARY_SLEEP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("^(?:sleep|delay|pause)(?:_?(?:ms|Ms|Millis|Milliseconds|Sec|Secs|Seconds))?$").expect("sleep name")
});

fn argument(call: Node, index: usize) -> Option<Node> {
    call.list("arguments").get(index).copied().flatten()
}

/// A method of an imported module or of `Bun`. The sleep of an object the file makes itself may run on its own clock.
fn of_library(scopes: &Scopes, callee: Node) -> bool {
    let root = std::iter::successors(callee.node("object"), |link| link.node("object")).last();
    let Some(root) = root.filter(|root| root.is("Identifier")) else {
        return false;
    };
    root.name().as_deref() == Some("Bun")
        || defs(scopes, root)
            .iter()
            .any(|found| found.kind == DefKind::ImportBinding)
}

pub fn is_library_sleep(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee").filter(|_| call.is("CallExpression")) else {
        return false;
    };
    let method = !callee.is("Identifier");
    let name = if method {
        property_name(Some(callee))
    } else {
        callee.name().map(|name| name.into_owned())
    };
    name.is_some_and(|name| LIBRARY_SLEEP.is_match(&name) && !(method && name.starts_with("pause")))
        && (!method || of_library(scopes, callee))
        && call.list("arguments").len() == 1
        && constant_number(scopes, argument(call, 0)).is_some_and(|delay| delay > 0.0)
        && resolve_function(scopes, Some(callee)).is_none()
}

/// The function whose value is this timer, when the file names it.
fn helper_of(timer: Node) -> Option<Node> {
    let value = chained(timer);
    let parent = value.parent()?;
    let returned = parent.is("ReturnStatement");
    let body = parent.is("ArrowFunctionExpression") && parent.node("body") == Some(value);
    if !(returned || body) {
        return None;
    }
    let function = if body { parent } else { enclosing_function(value)? };
    declared_function_name(function).map(|_| function)
}

/// The index of the parameter the helper takes its delay from.
fn delay_parameter(helper: Node, timer: Node) -> Option<usize> {
    let delay = timer.descendants().into_iter().find_map(|node| {
        let scheduled = node.is("CallExpression") && node.node("callee").is_some_and(is_set_timeout);
        if scheduled { argument(node, 1) } else { None }
    })?;
    let name = delay.name()?.into_owned();
    helper.list("params").iter().position(|param| {
        param
            .and_then(|param| param.name())
            .is_some_and(|found| found == name.as_str())
    })
}

fn helper_awaited<'s>(scopes: &Scopes<'_, 's>, helper: Node<'s>, timer: Node<'s>) -> bool {
    let Some(id) = declared_function_name(helper) else {
        return false;
    };
    let delay = delay_parameter(helper, timer);
    references_of(scopes, id).into_iter().any(|reference| {
        let call = reference
            .parent()
            .filter(|parent| parent.is("CallExpression") && parent.node("callee") == Some(reference));
        call.is_some_and(|call| {
            let flush = delay
                .and_then(|index| argument(call, index))
                .is_some_and(|value| is_tick_flush(Some(value)));
            !flush && waited(scopes, call) && !polled(call) && !handed_over(scopes, call)
        })
    })
}

/// A call of a helper that is reported at its own timer.
pub fn calls_timer_helper(scopes: &Scopes, call: Node, timer_promises: &ModuleBindings) -> bool {
    let callee = call.node("callee").filter(|_| call.is("CallExpression"));
    let Some(helper) = resolve_function(scopes, callee) else {
        return false;
    };
    helper.descendants().into_iter().any(|node| {
        node.is("NewExpression") && is_promise_executor_sleep(node, timer_promises) && helper_of(node) == Some(helper)
    })
}

fn done_parameter(node: Node) -> Option<String> {
    let function = node
        .ancestors()
        .filter(|ancestor| is_function_node(*ancestor))
        .find(|function| {
            let owner = function.parent().filter(|parent| parent.is("CallExpression"));
            owner
                .and_then(|owner| owner.node("callee"))
                .is_some_and(is_test_function_chain)
        })?;
    function
        .list("params")
        .last()
        .copied()
        .flatten()?
        .name()
        .map(|name| name.into_owned())
}

fn in_test(node: Node) -> bool {
    node.ancestors().any(|ancestor| {
        let callee = ancestor.node("callee").filter(|_| ancestor.is("CallExpression"));
        callee.is_some_and(is_test_function_chain)
    })
}

fn checks_in_a_timer(call: Node) -> bool {
    if !(call.node("callee").is_some_and(is_set_timeout) && !is_tick_flush(argument(call, 1)) && in_test(call)) {
        return false;
    }
    if call.ancestors().any(|ancestor| ancestor.is("NewExpression")) {
        return false;
    }
    let Some(done) = done_parameter(call) else { return false };
    let Some(callback) = argument(call, 0) else {
        return false;
    };
    if is_identifier_in(Some(callback), &[&done]) {
        return true;
    }
    if !is_function_node(callback) {
        return false;
    }
    callback.descendants().into_iter().any(|node| {
        let callee = node.node("callee").filter(|_| node.is("CallExpression"));
        let root = std::iter::successors(callee, |link| link.node("object").or_else(|| link.node("callee"))).last();
        let name = root.and_then(|root| root.name()).map(|name| name.into_owned());
        let failed = || !node.list("arguments").is_empty();
        if callee.is_some_and(|callee| property_name(Some(callee)).as_deref() == Some("fail")) {
            return false;
        }
        name.is_some_and(|name| name == "expect" || name == "assert" || name == done && !failed())
    })
}

/// `vi.useFakeTimers()`, `FakeTimers.install()` of sinon or `mock.timers.enable()` of `node:test`.
/// Whether the call fakes `setTimeout`: it does, unless it lists what it fakes without it, as `apis: ['Date']`.
fn covers_timeouts(method: Node) -> bool {
    let call = method.parent().filter(|parent| parent.is("CallExpression"));
    let listed: Vec<_> = call
        .into_iter()
        .flat_map(|call| call.descendants())
        .filter(|node| node.is("ArrayExpression"))
        .flat_map(|array| array.nodes("elements"))
        .filter_map(|element| element.text("value"))
        .collect();
    listed.is_empty() || listed.iter().any(|name| name == "setTimeout")
}

pub fn fakes_timers(view: &View) -> bool {
    view.nodes().filter(|node| node.is("MemberExpression")).any(|node| {
        let object = node.node("object");
        match property_name(Some(node)).as_deref() {
            Some("useFakeTimers") => covers_timeouts(node),
            Some("install") => is_identifier_in(object, &["FakeTimers", "fakeTimers"]),
            Some("enable") => property_name(object).as_deref() == Some("timers") && covers_timeouts(node),
            _ => false,
        }
    })
}

/// A timer that resolves with a value hands the test what it waits for.
fn resolves_with_value(timer: Node) -> bool {
    let executor = argument(timer, 0);
    let resolve = executor
        .and_then(|executor| executor.list("params").first().copied().flatten())
        .and_then(|param| param.name());
    let Some(resolve) = resolve else { return false };
    timer.descendants().into_iter().any(|node| {
        let callee = node.node("callee").filter(|_| node.is("CallExpression"));
        is_identifier_in(callee, &[&resolve]) && !node.list("arguments").is_empty()
    })
}

/// A sleep that says nothing of what it waits for: a bare timer, or a call with a fixed time.
fn blind(scopes: &Scopes, node: Node, timer_promises: &ModuleBindings) -> bool {
    match node.kind() {
        "NewExpression" => is_promise_executor_sleep(node, timer_promises) && !resolves_with_value(node),
        "CallExpression" => {
            let fixed = || constant_number(scopes, argument(node, 0)).is_some_and(|delay| delay > 0.0);
            is_library_sleep(scopes, node) || is_promise_executor_sleep(node, timer_promises) && fixed()
        }
        _ => false,
    }
}

fn unawaited_form<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>, timer_promises: &ModuleBindings) -> bool {
    if node.is("CallExpression") && checks_in_a_timer(node) {
        return !handed_over(scopes, node);
    }
    if !blind(scopes, node, timer_promises) {
        return false;
    }
    if let Some(helper) = helper_of(node) {
        return helper_awaited(scopes, helper, node);
    }
    !node.parent().is_some_and(|parent| parent.is("AwaitExpression"))
        && waited(scopes, node)
        && !handed_over(scopes, node)
        && !calls_timer_helper(scopes, node, timer_promises)
}

pub fn other_forms<'v>(view: &'v View, scopes: &Scopes<'_, 'v>, timer_promises: &ModuleBindings) -> Vec<Node<'v>> {
    if fakes_timers(view) {
        return Vec::new();
    }
    view.nodes()
        .filter(|node| unawaited_form(scopes, *node, timer_promises))
        .collect()
}
