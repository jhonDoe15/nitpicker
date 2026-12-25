//! `timeout-abandons-operation`: an operation raced against a timeout that is never told to stop. Ported from
//! `timeout-abandons-operation.mts`. The `fetch` and `node-fetch-timeout` settings carry the rule's options.
use super::entries::{combined_entries, operations_in};
use super::lifetime::{Race, cleans_up, closes_over_signal, passes_lifetime_owner, signal_parameter_of};
use super::syntax::{global_member_call, is_global_timer_call};
use super::timers::{TimerScope, is_timer, timeout_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::module_values::{Bindings, imported_function};
use crate::typescript::rules::security_values::{member_name, unwrapped};
use crate::typescript::rules::support::clipped_points;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::timeouts::config::constant_of;
use crate::typescript::rules::timeouts::http::clients::{
    AXIOS, Checks, ClientScope, GOT_METHODS, HTTP_METHODS, axios_position, is_namespace,
};
use crate::typescript::strings::is_space;

const RULE: &str = "timeout-abandons-operation";
const MAX_TEXT: usize = 40;
const ADVICE: &str = "Create an `AbortController`, abort it from the timeout path and pass `{ signal: controller.signal }` to the operation, or pass `AbortSignal.timeout(ms)` straight to an API that accepts `signal` and drop the race.";
const EXCEPTION: &str = "An exception fits only for background work that is meant to finish after the caller gave up.";

/// `calleeText`: the callee's text with runs of white space as one space, cut at 40 UTF-16 units.
fn callee_text(source: &str, callee: Node) -> String {
    let mut text = String::new();
    let mut spaced = false;
    for character in source[callee.start() as usize..callee.end() as usize].chars() {
        if is_space(character) {
            if !spaced {
                text.push(' ');
            }
            spaced = true;
        } else {
            text.push(character);
            spaced = false;
        }
    }
    clipped_points(&text, MAX_TEXT)
}

fn is_direct_call(callee: Node, bindings: &Bindings) -> bool {
    is_namespace(callee, bindings)
}

fn created_client<'s>(clients: &ClientScope<'_, '_, 's>, callee: Node<'s>) -> Option<&'static str> {
    let holder = unwrapped(if callee.is("MemberExpression") {
        callee.node("object")?
    } else {
        callee
    });
    let created = if holder.is("Identifier") {
        constant_of(clients.scopes, Some(holder))
    } else {
        None
    };
    let creator = created.filter(|created| created.is("CallExpression"))?.node("callee")?;
    if imported_function(clients.scopes, creator, &clients.axios).as_deref() == Some("create") {
        return Some(AXIOS);
    }
    (imported_function(clients.scopes, creator, &clients.got).as_deref() == Some("extend")).then_some("got")
}

fn is_instance_call<'s>(clients: &ClientScope<'_, '_, 's>, callee: Node<'s>) -> bool {
    let method = if callee.is("MemberExpression") {
        member_name(callee)
    } else {
        None
    };
    match created_client(clients, callee) {
        Some(AXIOS) => method.is_none() || axios_position(method.as_deref()).is_some(),
        Some(_) => method.as_deref().is_none_or(|method| GOT_METHODS.contains(&method)),
        None => false,
    }
}

/// `isClientCall`: a call of an HTTP client, which takes its own timeout.
fn is_client_call<'s>(clients: &ClientScope<'_, '_, 's>, node: Node<'s>) -> bool {
    let scopes = clients.scopes;
    let Some(raw) = node.node("callee") else { return false };
    let callee = unwrapped(raw);
    (clients.checks.fetch && clients.fetch_client(raw).is_some())
        || is_direct_call(callee, &clients.axios)
        || axios_position(imported_function(scopes, callee, &clients.axios).as_deref()).is_some()
        || is_direct_call(callee, &clients.got)
        || imported_function(scopes, callee, &clients.got).is_some_and(|method| GOT_METHODS.contains(&method.as_str()))
        || imported_function(scopes, raw, &clients.http).is_some_and(|method| HTTP_METHODS.contains(&method.as_str()))
        || is_instance_call(clients, callee)
}

struct Found<'v> {
    race: Race<'v>,
    timeout: String,
    losers: Vec<Node<'v>>,
}

fn race_timeout<'s>(timers: &TimerScope<'_, '_, 's>, node: Node<'s>) -> Option<Found<'s>> {
    let env = timers.env;
    let first = node.list("arguments").first().copied().flatten();
    constant_of(env.scopes, first).filter(|list| list.is("ArrayExpression"))?;
    if !global_member_call(env, Some(node), "Promise.race") {
        return None;
    }
    let entries = combined_entries(env, node);
    let timeouts: Vec<Option<String>> = entries.iter().map(|entry| timeout_of(timers, *entry)).collect();
    let timeout = timeouts.iter().flatten().next()?.clone();
    let races = entries
        .iter()
        .zip(&timeouts)
        .filter(|(_, found)| found.is_some())
        .map(|(entry, _)| *entry)
        .collect();
    let losers = entries
        .iter()
        .zip(&timeouts)
        .filter(|(entry, found)| found.is_none() && !is_timer(timers, **entry))
        .map(|(entry, _)| *entry)
        .collect();
    Some(Found {
        race: Race { node, timeouts: races },
        timeout,
        losers,
    })
}

fn is_abandoned<'s>(
    timers: &TimerScope<'_, '_, 's>,
    clients: &ClientScope<'_, '_, 's>,
    call: Node<'s>,
    race: &Race<'s>,
) -> bool {
    let env = timers.env;
    let Some(callee) = call.node("callee").map(unwrapped) else {
        return false;
    };
    (callee.is("Identifier") || callee.is("MemberExpression"))
        && !is_timer(timers, call)
        && !is_global_timer_call(env, Some(call))
        && !is_client_call(clients, call)
        && !passes_lifetime_owner(env, call)
        && !closes_over_signal(env, callee)
        && !cleans_up(env, call, race)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let off = |key: &str| context.setting(&format!("{RULE}.{key}")) == Some("false");
    let checks = Checks {
        fetch: !off("fetch"),
        skip_page_paths: false,
        node_fetch_timeout: !off("node-fetch-timeout"),
    };
    let program = view.program();
    let clients = ClientScope::of(scopes, view, checks);
    let timers = TimerScope::of(env, program);
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(race) = race_timeout(&timers, node) else {
            continue;
        };
        let losers = race.losers.iter().flat_map(|entry| operations_in(env, *entry));
        for call in losers.filter(|call| is_abandoned(&timers, &clients, *call, &race.race)) {
            let callee = call.node("callee").unwrap_or(call);
            let parameter = signal_parameter_of(env, callee);
            let operation = callee_text(env.source, callee);
            let tail = match &parameter {
                None => format!(
                    "when the timeout wins, the call keeps running and repeats its side effects if the caller retries. {ADVICE} {EXCEPTION}"
                ),
                Some(parameter) => format!(
                    "and this call leaves out its `{parameter}` parameter, so it keeps running after the timeout wins and a retry overlaps it. {ADVICE} {EXCEPTION}"
                ),
            };
            let separator = if parameter.is_none() { ": " } else { ", " };
            found.push((
                call,
                format!(
                    "`Promise.race` with {} does not stop `{operation}`{separator}{tail}",
                    race.timeout
                ),
            ));
        }
    }
    for (call, message) in found {
        context.report_range(RULE, call.start(), Some(call.end()), message);
    }
}
