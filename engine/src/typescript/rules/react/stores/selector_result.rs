//! `react-no-unstable-selector-result`: a store selector that returns a new object or array on every call.
use super::connect_props::connected_props;
use super::fresh_values::function_of;
use super::hooks::{StoreHook, store_hook_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::memo_props::fallbacks::fresh_selected;
use crate::typescript::rules::react::module_values::facts_of;

const RULE: &str = "react-no-unstable-selector-result";

fn message(hook: StoreHook, what: &str) -> String {
    match hook {
        StoreHook::Redux => format!(
            "This `useSelector` selector returns {what}, made anew on each call that reaches it (a fallback is reached \
             whenever the value is missing), so the component then renders again after every dispatched action, \
             whatever it changed. Select each stored value with its own `useSelector` call, move \
             the work into a `createSelector` selector, or pass `shallowEqual` as the second argument. An exception \
             fits only when the component must render on every action."
        ),
        _ => format!(
            "This store selector returns {what}, made anew on each call that reaches it (a fallback is reached \
             whenever the value is missing): Zustand 5 then throws \"Maximum update depth exceeded\" and \
             Zustand 4 renders the component on every store change. Select each stored value with its own call or \
             wrap the selector in `useShallow(...)`. An exception fits only when the component must render on every \
             store change."
        ),
    }
}

fn connect_message(prop: &str, what: &str) -> String {
    format!(
        "`{prop}` is {what}, made anew on each call of this function for `connect` that reaches it (a fallback is \
         reached whenever the value is missing), so the component then renders again after every dispatched action, \
         whatever it changed. Pick the stored value and work the rest out in the component with \
         `useMemo`, or move the work into a `createSelector` selector made once for each component."
    )
}

fn selector_position(hook: StoreHook) -> usize {
    usize::from(hook == StoreHook::ZustandStore)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let (path, program) = (context.file.path, context.file.program);
    let facts = std::cell::OnceCell::new();
    let mut found = Vec::new();
    let mut reported = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        for connected in connected_props(scopes, call) {
            if !reported.contains(&connected.value) {
                reported.push(connected.value);
                found.push((
                    connected.value.start(),
                    connected.value.end(),
                    connect_message(&connected.prop, &connected.what),
                ));
            }
        }
        let arguments = call.list("arguments");
        let Some(selector) = arguments.last().copied().flatten() else {
            continue;
        };
        let Some(callee) = call.node("callee").filter(|callee| callee.is("Identifier")) else {
            continue;
        };
        let Some(what) = function_of(scopes, selector).and_then(|written| fresh_selected(scopes, written)) else {
            continue;
        };
        let own = || {
            facts
                .get_or_init(|| std::sync::Arc::new(facts_of(path, program)))
                .clone()
        };
        let Some(hook) = store_hook_of(scopes, own, callee) else {
            continue;
        };
        if arguments.len() == selector_position(hook) + 1 {
            found.push((selector.start(), selector.end(), message(hook, &what)));
        }
    }
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
