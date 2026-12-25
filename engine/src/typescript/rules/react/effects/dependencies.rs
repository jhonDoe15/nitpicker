//! `react-effect-needs-dependencies`: an effect without a dependency array that calls a state setter, so it runs
//! and renders again after every render.
use super::argument;
use crate::typescript::rules::Context;
use crate::typescript::rules::react::{defs_of, hook_name, is_function, name_of};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const RULE: &str = "react-effect-needs-dependencies";
const EFFECT_HOOKS: [&str; 3] = ["useEffect", "useLayoutEffect", "useInsertionEffect"];
const STATE_HOOKS: [&str; 2] = ["useState", "useReducer"];
const GUARDS: [&str; 3] = ["IfStatement", "ConditionalExpression", "LogicalExpression"];

/// `/^<prefix>[A-Z]/u`.
pub fn prefixed(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|first| first.is_ascii_uppercase())
}

fn is_setter_name(definition: &Def) -> bool {
    definition.name.name().is_some_and(|name| prefixed(&name, "set"))
}

fn declarator_parts<'s>(definition: &Def<'s>) -> Option<(Node<'s>, Option<Node<'s>>)> {
    (definition.kind == DefKind::Variable)
        .then(|| definition.node.node("id"))
        .flatten()
        .map(|id| (id, definition.node.node("init")))
}

fn is_state_hook_result(scopes: &Scopes, definition: &Def) -> bool {
    let Some((id, Some(init))) = declarator_parts(definition) else {
        return false;
    };
    if !id.is("ArrayPattern") || !init.is("CallExpression") {
        return false;
    }
    let hook = init.node("callee").and_then(|callee| hook_name(scopes, callee));
    hook.is_some_and(|hook| STATE_HOOKS.contains(&hook.as_str()))
        && id.list("elements").get(1).copied().flatten() == Some(definition.name)
}

fn is_hook_result_setter(scopes: &Scopes, definition: &Def) -> bool {
    if !is_setter_name(definition) {
        return false;
    }
    let Some((id, Some(init))) = declarator_parts(definition) else {
        return false;
    };
    if !(id.is("ObjectPattern") || id.is("ArrayPattern")) || !init.is("CallExpression") {
        return false;
    }
    let callee = init.node("callee");
    let hook = callee
        .and_then(|callee| hook_name(scopes, callee))
        .or_else(|| name_of(callee))
        .unwrap_or_default();
    prefixed(&hook, "use")
}

fn is_setter_parameter(scopes: &Scopes, definition: &Def) -> bool {
    if !is_setter_name(definition) {
        return false;
    }
    if definition.kind == DefKind::Parameter {
        return true;
    }
    let Some((id, Some(init))) = declarator_parts(definition) else {
        return false;
    };
    id.is("ObjectPattern")
        && init.is("Identifier")
        && defs_of(scopes, init).is_some_and(|found| found.iter().any(|found| found.kind == DefKind::Parameter))
}

fn setter_name(scopes: &Scopes, callee: Node) -> Option<String> {
    if !callee.is("Identifier") {
        return None;
    }
    let definitions = defs_of(scopes, callee).unwrap_or_default();
    let setter = definitions.iter().any(|definition| {
        is_state_hook_result(scopes, definition)
            || is_setter_parameter(scopes, definition)
            || is_hook_result_setter(scopes, definition)
    });
    if setter { name_of(Some(callee)) } else { None }
}

fn effect_without_dependencies<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Option<Node<'s>> {
    let hook = call.node("callee").and_then(|callee| hook_name(scopes, callee))?;
    let callback = argument(call, 0)?;
    let single = call.list("arguments").len() == 1;
    (EFFECT_HOOKS.contains(&hook.as_str()) && single && is_function(callback) && !callback.flag("async"))
        .then_some(callback)
}

fn is_guarded(node: Node, enclosing: Node) -> bool {
    node.ancestors()
        .take_while(|ancestor| *ancestor != enclosing)
        .any(|ancestor| GUARDS.contains(&ancestor.kind()))
}

fn measures_ref(scopes: &Scopes, text: &str, effect: Node) -> bool {
    let layout = effect
        .node("callee")
        .and_then(|callee| hook_name(scopes, callee))
        .as_deref()
        == Some("useLayoutEffect");
    layout && text[effect.start() as usize..effect.end() as usize].contains(".current")
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut effects: HashMap<u32, Node> = HashMap::new();
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        if let Some(callback) = effect_without_dependencies(scopes, node) {
            effects.insert(callback.index, node);
            continue;
        }
        let Some(name) = node.node("callee").and_then(|callee| setter_name(scopes, callee)) else {
            continue;
        };
        let Some(enclosing) = node.ancestors().find(|ancestor| is_function(*ancestor)) else {
            continue;
        };
        let Some(effect) = effects.remove(&enclosing.index) else {
            continue;
        };
        if !is_guarded(node, enclosing) && !measures_ref(scopes, text, effect) {
            found.push((effect, name));
        }
    }
    for (effect, name) in found {
        let message = format!(
            "This effect has no dependency array, so it runs after every render, and it calls `{name}`, which renders again. List what the effect reads (`}}, [filter]);`), or `[]` to run once."
        );
        context.report_range(RULE, effect.start(), Some(effect.end()), message);
    }
}
