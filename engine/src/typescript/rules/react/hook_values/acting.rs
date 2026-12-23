//! Whether an effect does something each run is paid for: it sets state, sends a request, moves the browser's
//! history or subscribes.
use crate::typescript::rules::react::effects::callee_name;
use crate::typescript::rules::react::{defs_of, name_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const REQUESTS: [&str; 2] = ["fetch", "sendBeacon"];
const MEMBERS: [&str; 6] = ["pushState", "replaceState", "subscribe", "addEventListener", "then", "send"];
const ROUTERS: [&str; 3] = ["router", "history", "navigation"];
const MOVES: [&str; 2] = ["push", "replace"];
const STATE_HOOKS: [&str; 2] = ["useState", "useReducer"];

fn is_state_setter(scopes: &Scopes, callee: Node) -> bool {
    let definitions = defs_of(scopes, callee).unwrap_or_default();
    definitions.iter().any(|definition| {
        if definition.kind != DefKind::Variable {
            return false;
        }
        let pattern = definition.node.node("id").filter(|id| id.is("ArrayPattern"));
        let second = pattern.and_then(|pattern| pattern.list("elements").get(1).copied().flatten());
        let hook = definition.node.node("init").filter(|init| init.is("CallExpression"));
        let hook = hook.and_then(|call| call.node("callee")).and_then(callee_name);
        second == Some(definition.name) && hook.is_some_and(|hook| STATE_HOOKS.contains(&hook.as_str()))
    })
}

fn acts(scopes: &Scopes, call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    let name = callee_name(callee)?;
    if callee.is("Identifier") {
        return (REQUESTS.contains(&name.as_str()) || is_state_setter(scopes, callee)).then_some(name);
    }
    let owner = callee.node("object").and_then(|object| name_of(Some(object)));
    let moves = MOVES.contains(&name.as_str()) && owner.is_some_and(|owner| ROUTERS.contains(&owner.as_str()));
    (moves || MEMBERS.contains(&name.as_str()) || REQUESTS.contains(&name.as_str())).then_some(name)
}

/// The first call in the effect that acts.
pub fn action(scopes: &Scopes, callback: Node) -> Option<String> {
    callback.descendants().into_iter().filter(|node| node.is("CallExpression")).find_map(|call| acts(scopes, call))
}
