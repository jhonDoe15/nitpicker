//! `no-uncleared-timeout`: a `setTimeout` started per call or per event whose handle is dropped. Ported from
//! `no-uncleared-timeout.mts`.
use super::contexts::{
    abandons_promise_timer, clears_timeouts, discarded_timeout, disposable_class, guards_liveness, in_effect_callback,
    promise_executor, state_setters, updates_component, uses_this,
};
use crate::typescript::rules::Context;
use crate::typescript::rules::runtime::lifecycles::per_item::per_item_method;
use crate::typescript::rules::runtime::lifecycles::scopes::{nearest_class, nearest_function, react_component};
use crate::typescript::rules::support::view::{Node, Value};

const RULE: &str = "no-uncleared-timeout";
const FORMS: &str = "Keep the handle and clear it when the work settles (`finally`), on unmount (effect cleanup) or in dispose, or pass an AbortSignal the owner aborts.";
const EXCEPTION: &str = " An exception fits only when the callback must run after the owner is gone.";

fn component_finding(call: Node, callback: Node) -> Option<String> {
    let component = react_component(call)?;
    let handler = nearest_function(call)?;
    let reported = handler != component
        && !in_effect_callback(call, component)
        && updates_component(callback, &state_setters(component))
        && !clears_timeouts(component);
    reported.then(|| {
        format!("This setTimeout in an event handler updates state and its handle is dropped, so it runs after the component unmounts and stacks when the handler runs again. Keep the id in a ref, clear it before starting a new one and in an effect cleanup.{EXCEPTION}")
    })
}

fn owner_finding(call: Node, callback: Node) -> Option<String> {
    let class_body = nearest_class(call)?;
    let per_item = per_item_method(call)?;
    let reported = disposable_class(class_body) && uses_this(callback) && !clears_timeouts(class_body);
    reported.then(|| {
        format!("This setTimeout in {}() runs per event, calls back into the instance and its handle is dropped, so it fires after the instance is disposed and stacks when the method runs again. {FORMS}{EXCEPTION}", per_item.name)
    })
}

fn finding_for(call: Node, callback: Node) -> Option<String> {
    if let Some(executor) = promise_executor(call) {
        return abandons_promise_timer(executor, callback).then(|| {
            format!("This setTimeout rejects or aborts the promise after a delay, but its handle is dropped, so the timer stays armed after the promise settles another way and keeps the process and the closure alive. {FORMS}{EXCEPTION}")
        });
    }
    if react_component(call).is_none() {
        owner_finding(call, callback)
    } else {
        component_finding(call, callback)
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(callback) = discarded_timeout(call) else {
            continue;
        };
        let immediate = call
            .nodes("arguments")
            .get(1)
            .is_some_and(|delay| delay.is("Literal") && delay.get("value") == Value::Number(0.0));
        if immediate || guards_liveness(callback) {
            continue;
        }
        found.extend(finding_for(call, callback).map(|message| (call.start(), call.end(), message)));
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
