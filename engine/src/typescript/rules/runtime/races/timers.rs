//! `timeout-entries.mts`: the entries of a race that are timers, and whether they reject.
use super::entries::returned_values;
use super::syntax::{global_member_call, is_global_timer_call, is_promise_construction, nodes_in, own_nodes_in};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::module_values::{Bindings, bindings_of, imported_function};
use crate::typescript::rules::security_values::{defs, is_function_node, member_name, unwrapped};
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::timeouts::config::{constant_of, resolve_function};
use std::collections::HashSet;

const TIMER_MODULES: &[&str] = &["timers/promises", "node:timers/promises"];
const EVENT_MODULES: &[&str] = &["events", "node:events"];
const TIMEOUT_HELPERS: [&str; 5] = [
    "rejectAfter",
    "rejectAfterTimeout",
    "rejectOnTimeout",
    "timeoutAfter",
    "timeoutPromise",
];
const CHAIN_METHODS: [&str; 3] = ["then", "catch", "finally"];
const TIMER_CALLS: [&str; 2] = ["setTimeout", "clearTimeout"];
const PROMISE_REJECT: &str = "Promise.reject";
const MAX_DEPTH: usize = 4;

/// `TimeoutBindings` and the environment of the file.
pub struct TimerScope<'c, 'a, 's> {
    pub env: Env<'c, 'a, 's>,
    timers: Bindings,
    events: Bindings,
}

impl<'c, 'a, 's> TimerScope<'c, 'a, 's> {
    pub fn of(env: Env<'c, 'a, 's>, program: Node<'s>) -> TimerScope<'c, 'a, 's> {
        TimerScope {
            env,
            timers: bindings_of(program, TIMER_MODULES),
            events: bindings_of(program, EVENT_MODULES),
        }
    }
}

#[derive(Clone)]
struct Timer {
    text: String,
    rejects: bool,
}

fn named_in(root: Node, name: &str) -> bool {
    nodes_in(Some(root))
        .into_iter()
        .any(|node| is_identifier(Some(node), name))
}
fn timer_executor<'s>(scope: &TimerScope<'_, '_, 's>, node: Node<'s>) -> Option<Timer> {
    if !(node.is("NewExpression") && is_promise_construction(scope.env, Some(node))) {
        return None;
    }
    let executor = node
        .list("arguments")
        .first()
        .copied()
        .flatten()
        .filter(|executor| is_function_node(*executor))?;
    let timers: Vec<Node> = nodes_in(executor.node("body"))
        .into_iter()
        .filter(|inner| is_global_timer_call(scope.env, Some(*inner)))
        .collect();
    if timers.is_empty() {
        return None;
    }
    let reject = executor
        .nodes("params")
        .get(1)
        .copied()
        .filter(|reject| reject.is("Identifier"));
    let rejects = reject
        .and_then(|reject| reject.name())
        .is_some_and(|name| timers.iter().any(|timer| named_in(*timer, &name)));
    Some(Timer {
        text: "a `new Promise` around `setTimeout`".into(),
        rejects,
    })
}

fn is_timers_promises_call<'s>(scope: &TimerScope<'_, '_, 's>, node: Node<'s>) -> bool {
    node.is("CallExpression")
        && node.node("callee").is_some_and(|callee| {
            imported_function(scope.env.scopes, callee, &scope.timers).as_deref() == Some("setTimeout")
        })
}

fn is_signal_timeout<'s>(scope: &TimerScope<'_, '_, 's>, node: Option<Node<'s>>) -> bool {
    global_member_call(scope.env, constant_of(scope.env.scopes, node), "AbortSignal.timeout")
}

fn is_events_once<'s>(scope: &TimerScope<'_, '_, 's>, node: Node<'s>) -> bool {
    node.is("CallExpression")
        && node
            .node("callee")
            .is_some_and(|callee| imported_function(scope.env.scopes, callee, &scope.events).as_deref() == Some("once"))
        && is_signal_timeout(scope, node.list("arguments").first().copied().flatten())
}

fn direct_timeout<'s>(scope: &TimerScope<'_, '_, 's>, target: Node<'s>) -> Option<Timer> {
    if let Some(executor) = timer_executor(scope, target) {
        return Some(executor);
    }
    if is_timers_promises_call(scope, target) {
        return Some(Timer {
            text: "`setTimeout` from `node:timers/promises`".into(),
            rejects: false,
        });
    }
    is_events_once(scope, target).then(|| Timer {
        text: "`once(AbortSignal.timeout(...), \"abort\")`".into(),
        rejects: false,
    })
}

fn parameter_names(nodes: &[Node]) -> HashSet<String> {
    let functions = nodes.iter().filter(|node| is_function_node(**node));
    functions
        .flat_map(|function| function.nodes("params"))
        .filter(|param| param.is("Identifier"))
        .filter_map(|param| param.name().map(|name| name.into_owned()))
        .collect()
}

fn is_timer_only_call<'s>(scope: &TimerScope<'_, '_, 's>, node: Node<'s>, parameters: &HashSet<String>) -> bool {
    let env = scope.env;
    let callee = node.node("callee");
    if node.is("NewExpression") {
        let error = callee
            .is_some_and(|callee| callee.is("Identifier") && callee.name().is_some_and(|name| name.ends_with("Error")));
        return is_promise_construction(env, Some(node)) || error;
    }
    let callee = callee.map(unwrapped);
    if let Some(member) = callee.filter(|callee| callee.is("MemberExpression")) {
        let method = member_name(member).unwrap_or_default();
        return method == "unref"
            || CHAIN_METHODS.contains(&method.as_str())
            || global_member_call(env, Some(node), PROMISE_REJECT);
    }
    let name = callee
        .filter(|callee| callee.is("Identifier"))
        .and_then(|callee| callee.name());
    let known = name.as_deref().is_some_and(|name| TIMER_CALLS.contains(&name));
    let settled = name.as_deref().is_some_and(|name| parameters.contains(name));
    known || settled || is_global_timer_call(env, Some(node)) || is_timers_promises_call(scope, node)
}

fn rejects_in<'s>(scope: &TimerScope<'_, '_, 's>, function: Node<'s>, body: Node<'s>) -> bool {
    own_nodes_in(body).into_iter().any(|node| {
        (function.flag("async") && node.is("ThrowStatement"))
            || global_member_call(scope.env, Some(node), PROMISE_REJECT)
    })
}

fn throws_from<'s>(scope: &TimerScope<'_, '_, 's>, target: Node<'s>) -> bool {
    let Some(callee) = target
        .node("callee")
        .map(unwrapped)
        .filter(|callee| target.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    if member_name(callee).as_deref() != Some("then") {
        return false;
    }
    let callback = target
        .list("arguments")
        .first()
        .copied()
        .flatten()
        .map(unwrapped)
        .filter(|callback| is_function_node(*callback));
    let body = callback.and_then(|callback| callback.node("body"));
    body.is_some_and(|body| {
        own_nodes_in(body)
            .into_iter()
            .any(|node| node.is("ThrowStatement") || global_member_call(scope.env, Some(node), PROMISE_REJECT))
    })
}

/// `chainLink`: the object a `then`, `catch` or `finally` call is made on.
fn chain_base(target: Node) -> Option<Node> {
    let callee = target
        .node("callee")
        .map(unwrapped)
        .filter(|callee| target.is("CallExpression") && callee.is("MemberExpression"))?;
    member_name(callee)
        .is_some_and(|name| CHAIN_METHODS.contains(&name.as_str()))
        .then(|| callee.node("object"))
        .flatten()
}

fn chained_timer<'s>(
    scope: &TimerScope<'_, '_, 's>,
    entry: Node<'s>,
    find: &dyn Fn(Node<'s>) -> Option<Timer>,
) -> Option<Timer> {
    let mut chain = vec![entry];
    let mut thrown = false;
    let mut index = 0;
    while index < chain.len() {
        let current = chain[index];
        index += 1;
        let target = constant_of(scope.env.scopes, Some(current))?;
        if let Some(found) = find(target) {
            return Some(Timer {
                rejects: found.rejects || thrown,
                ..found
            });
        }
        let base = chain_base(target);
        thrown = thrown || (base.is_some() && throws_from(scope, target));
        if let Some(base) = base.filter(|_| chain.len() <= MAX_DEPTH) {
            chain.push(base);
        }
    }
    None
}

fn timer_function<'s>(scope: &TimerScope<'_, '_, 's>, function: Node<'s>) -> Option<bool> {
    let body = function.node("body")?;
    let nodes = nodes_in(Some(body));
    let parameters = parameter_names(&nodes_in(Some(function)));
    let timers: Vec<Timer> = nodes.iter().filter_map(|node| direct_timeout(scope, *node)).collect();
    let calls = nodes
        .iter()
        .filter(|node| node.is("CallExpression") || node.is("NewExpression"));
    if timers.is_empty()
        || !calls
            .into_iter()
            .all(|node| is_timer_only_call(scope, *node, &parameters))
    {
        return None;
    }
    let returned: Vec<Option<Timer>> = returned_values(function)
        .into_iter()
        .map(|value| chained_timer(scope, value, &|target| direct_timeout(scope, target)))
        .collect();
    let rejects = timers.iter().any(|timer| timer.rejects) || returned.iter().flatten().any(|timer| timer.rejects);
    Some(rejects || rejects_in(scope, function, body))
}

fn imported_helper<'s>(scope: &TimerScope<'_, '_, 's>, callee: Node<'s>) -> bool {
    let Some(definition) = defs(scope.env.scopes, callee)
        .into_iter()
        .next()
        .filter(|definition| definition.kind == DefKind::ImportBinding)
    else {
        return false;
    };
    let Some(imported) = definition
        .node
        .node("imported")
        .filter(|_| definition.node.is("ImportSpecifier"))
    else {
        return false;
    };
    let name = if imported.is("Identifier") {
        imported.name().map(|name| name.into_owned())
    } else if matches!(imported.get("value"), Value::Text(..)) {
        imported.text("value").map(|text| text.into_owned())
    } else {
        None
    };
    name.is_some_and(|name| TIMEOUT_HELPERS.contains(&name.as_str()))
}

fn helper_timeout<'s>(scope: &TimerScope<'_, '_, 's>, target: Node<'s>) -> Option<Timer> {
    let callee = target
        .node("callee")
        .filter(|_| target.is("CallExpression"))
        .map(unwrapped)
        .filter(|callee| callee.is("Identifier"))?;
    let text = format!("`{}(...)`", callee.name()?);
    let local = resolve_function(scope.env.scopes, Some(callee)).and_then(|function| timer_function(scope, function));
    if let Some(rejects) = local {
        return Some(Timer { text, rejects });
    }
    imported_helper(scope, callee).then_some(Timer { text, rejects: true })
}

fn timer_of<'s>(scope: &TimerScope<'_, '_, 's>, entry: Node<'s>) -> Option<Timer> {
    chained_timer(scope, entry, &|target| {
        direct_timeout(scope, target).or_else(|| helper_timeout(scope, target))
    })
}

/// `isTimer`.
pub fn is_timer<'s>(scope: &TimerScope<'_, '_, 's>, entry: Node<'s>) -> bool {
    timer_of(scope, entry).is_some()
}

/// `timeoutOf`: how the message names the timer, when it rejects.
pub fn timeout_of<'s>(scope: &TimerScope<'_, '_, 's>, entry: Node<'s>) -> Option<String> {
    timer_of(scope, entry)
        .filter(|timer| timer.rejects)
        .map(|timer| timer.text)
}
