//! `react-no-unstable-selector-result`: a store selector that returns a new object or array on every call.
use super::fresh_values::{fresh_return, fresh_value};
use super::hooks::{StoreHook, store_hook_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::module_values::facts_of;

const RULE: &str = "react-no-unstable-selector-result";

fn message(hook: StoreHook, what: &str) -> String {
    match hook {
        StoreHook::Redux => format!(
            "This `useSelector` selector returns {what} on every call, so the component renders again after every \
             dispatched action, whatever it changed. Select each stored value with its own `useSelector` call, move \
             the work into a `createSelector` selector, or pass `shallowEqual` as the second argument. An exception \
             fits only when the component must render on every action."
        ),
        _ => format!(
            "This store selector returns {what} on every call: Zustand 5 throws \"Maximum update depth exceeded\" and \
             Zustand 4 renders the component on every store change. Select each stored value with its own call or \
             wrap the selector in `useShallow(...)`. An exception fits only when the component must render on every \
             store change."
        ),
    }
}

fn selector_position(hook: StoreHook) -> usize {
    if hook == StoreHook::ZustandStore { 1 } else { 0 }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let (path, program) = (context.file.path, context.file.program);
    let facts = std::cell::OnceCell::new();
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let arguments = call.list("arguments");
        let Some(selector) = arguments.last().copied().flatten() else { continue };
        let Some(callee) = call.node("callee").filter(|callee| callee.is("Identifier")) else { continue };
        if !(selector.is("ArrowFunctionExpression") || selector.is("FunctionExpression")) {
            continue;
        }
        let Some(what) = fresh_return(selector, fresh_value) else { continue };
        let own = || facts.get_or_init(|| std::sync::Arc::new(facts_of(path, program))).clone();
        let Some(hook) = store_hook_of(scopes, own, callee) else { continue };
        if arguments.len() == selector_position(hook) + 1 {
            found.push((selector.start(), selector.end(), message(hook, &what)));
        }
    }
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
