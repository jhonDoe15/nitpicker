//! `no-per-call-registration`: a per-call method that registers a disposable or a process listener that lives as
//! long as its owner. Ported from `no-per-call-registration.mts`.
use super::calls::{clears_store, is_lazy_init, registration_of, removes_itself, replaces_previous};
use crate::typescript::rules::Context;
use crate::typescript::rules::runtime::lifecycles::per_item::per_item_method;
use crate::typescript::rules::runtime::lifecycles::scopes::{callee_property, calls_in, is_function, nearest_class};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-per-call-registration";
const EXCEPTION: &str = " An exception fits only when the method is meant to run once.";
const PROCESS_RELEASES: &[&str] = &["off", "removeListener", "removeAllListeners"];

fn process_listener(call: Node) -> bool {
    let Some(callee) = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
    else {
        return false;
    };
    name_of(callee.node("object")).as_deref() == Some("process")
        && matches!(name_of(callee.node("property")).as_deref(), Some("on" | "addListener"))
        && call
            .nodes("arguments")
            .get(1)
            .is_some_and(|handler| is_function(*handler))
}

fn removes_process_listener(method: Node) -> bool {
    calls_in(method).into_iter().any(|call| {
        callee_property(call).is_some_and(|name| PROCESS_RELEASES.contains(&name.as_str()))
            && call.node("callee").is_some_and(|callee| {
                callee.is("MemberExpression") && name_of(callee.node("object")).as_deref() == Some("process")
            })
    })
}

fn finding(source: &str, call: Node) -> Option<String> {
    let class_body = nearest_class(call)?;
    let registration = registration_of(source, call, class_body);
    let process = registration.is_none() && process_listener(call);
    if registration.is_none() && !process {
        return None;
    }
    let per_item = per_item_method(call)?;
    if is_lazy_init(per_item.method) {
        return None;
    }
    let method = &per_item.name;
    if let Some(registration) = registration {
        let kept = !replaces_previous(call, per_item.method)
            && !removes_itself(source, &registration)
            && !clears_store(source, &registration, class_body);
        return kept.then(|| {
            let store = &registration.label;
            format!("{store} runs in {method}(), which runs once per event or item, so every call leaves one more disposable in the owner's store until the owner is disposed. Register it once in the constructor or a field initializer, keep a per-call handle in a `MutableDisposable` or a store that is cleared when the work ends, or return the disposable to the caller.{EXCEPTION}")
        });
    }
    (!removes_process_listener(per_item.method)).then(|| {
        format!("process.on(...) runs in {method}(), which runs once per event or item, so every call adds another process listener that nothing removes. Keep the handler in a variable and remove it with process.off() when the work ends, or register it once.{EXCEPTION}")
    })
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let source = context.file.text;
    let found: Vec<_> = view
        .nodes()
        .filter(|node| node.is("CallExpression"))
        .filter_map(|call| finding(source, call).map(|message| (call.start(), call.end(), message)))
        .collect();
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
