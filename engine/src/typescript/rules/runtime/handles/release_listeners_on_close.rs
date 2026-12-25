//! `release-listeners-on-close`: a listener or timer a long-lived scope registers that nothing in its close function
//! releases. Ported from `release-listeners-on-close.mts`.
use super::releases::{
    clears_handle, container_with_closers, inside_promise_executor, is_one_shot, normalized, releases_listener,
    runs_once, timer_handle,
};
use crate::typescript::rules::Context;
use crate::typescript::rules::runtime::lifecycles::close::function_name;
use crate::typescript::rules::runtime::lifecycles::owners::{CloseScope, close_scope};
use crate::typescript::rules::runtime::lifecycles::scopes::source_of;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::composition_root::is_composition_root;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "release-listeners-on-close";
const REGISTER_METHODS: &[&str] = &["on", "addListener", "addEventListener"];
const TIMERS: &[&str] = &["setTimeout", "setInterval"];
const EXCEPTION: &str = " An exception fits only when the emitter or timer dies with this scope.";

fn closer_name(owner: &CloseScope) -> String {
    owner
        .closers
        .first()
        .and_then(|closer| function_name(*closer))
        .unwrap_or_default()
}

fn listener_finding<'v>(scopes: &Scopes<'_, 'v>, source: &str, call: Node<'v>) -> Option<String> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let method = name_of(callee.node("property")).filter(|method| REGISTER_METHODS.contains(&method.as_str()))?;
    let arguments = call.nodes("arguments");
    if arguments.len() < 2 || is_one_shot(call) {
        return None;
    }
    let object = callee.node("object")?;
    let owner = close_scope(scopes, object)?;
    let receiver = normalized(source, object);
    if runs_once(call, &owner) || releases_listener(source, owner.container, &receiver) {
        return None;
    }
    let target = format!("{receiver}.{method}({})", source_of(source, arguments[0]));
    let closer = closer_name(&owner);
    Some(format!(
        "{target} adds a listener to a long-lived emitter, but nothing in this scope removes it, so listeners pile up on each call and keep firing after {closer}(). Keep the handler in a variable and remove it with off() in {closer}, register it with once, or pass {{ signal }} that {closer} aborts.{EXCEPTION}"
    ))
}

fn timer_finding<'v>(scopes: &Scopes<'_, 'v>, source: &str, call: Node<'v>) -> Option<String> {
    let callee = call.node("callee").filter(|callee| callee.is("Identifier"))?;
    let timer = name_of(Some(callee)).filter(|timer| TIMERS.contains(&timer.as_str()))?;
    if inside_promise_executor(call) {
        return None;
    }
    let handle = timer_handle(call);
    let owner = handle.and_then(|handle| close_scope(scopes, handle)).or_else(|| {
        if timer == "setInterval" {
            container_with_closers(call)
        } else {
            None
        }
    })?;
    if let Some(handle) = handle
        && clears_handle(source, owner.container, &normalized(source, handle))
    {
        return None;
    }
    let clearer = if timer == "setTimeout" {
        "clearTimeout"
    } else {
        "clearInterval"
    };
    let closer = closer_name(&owner);
    Some(format!(
        "{timer}(...) starts a timer that nothing in this scope clears, so it fires after {closer}() and can restart work. Keep the handle (this.timer = {timer}(...)) and call {clearer}(this.timer) in {closer}.{EXCEPTION}"
    ))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    if is_composition_root(context, RULE) {
        return;
    }
    let source = context.file.text;
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        for message in [
            listener_finding(scopes, source, call),
            timer_finding(scopes, source, call),
        ]
        .into_iter()
        .flatten()
        {
            found.push((call.start(), call.end(), message));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
