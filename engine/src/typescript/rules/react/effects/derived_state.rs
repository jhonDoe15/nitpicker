//! `react-no-effect-derived-state`: a `useState` setter called from an effect body (or a function the effect calls
//! right away), which mirrors props or state, resets state, or copies browser storage.
use super::dependencies::prefixed;
use super::{argument, called_by, reads_dom};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::{
    catching_clause, defs_of, enclosing_function, hook_name, is_effect_callback, name_of, references_of, runs_once,
};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{Def, Scopes};
use crate::typescript::rules::support::view::{Node, Value};

const RULE: &str = "react-no-effect-derived-state";
const DERIVED: &str = "Do not set state from an effect to mirror props or state. Compute the value during render (`const total = price * quantity;`). An exception fits only when this effect synchronizes with an external system.";
const RESET: &str = "Do not reset state from an effect when a prop changes: render the component with that prop as its `key` (`<Form key={userId} />`), so React starts it with fresh state. An exception fits only when this effect synchronizes with an external system.";
const STORAGE: &str = "Do not copy browser storage into state from an effect: read it during render with `useSyncExternalStore(subscribe, () => localStorage.getItem(key))`, which also follows changes from other tabs. An exception fits only when this effect synchronizes with an external system.";
const STORAGE_NAMES: [&str; 2] = ["localStorage", "sessionStorage"];
const GLOBAL_OBJECTS: [&str; 3] = ["window", "globalThis", "self"];

fn is_use_state_call(scopes: &Scopes, node: Option<Node>) -> bool {
    node.filter(|node| node.is("CallExpression"))
        .and_then(|call| call.node("callee"))
        .and_then(|callee| hook_name(scopes, callee))
        .as_deref()
        == Some("useState")
}

fn is_state_tuple(scopes: &Scopes, identifier: Node) -> bool {
    let definitions = defs_of(scopes, identifier).unwrap_or_default();
    definitions.iter().any(|definition| {
        definition.node.is("VariableDeclarator") && is_use_state_call(scopes, definition.node.node("init"))
    })
}

fn is_setter_index_access(scopes: &Scopes, init: Option<Node>) -> bool {
    let Some(init) = init.filter(|init| init.is("MemberExpression") && init.flag("computed")) else {
        return false;
    };
    let index = init
        .node("property")
        .is_some_and(|property| property.is("Literal") && property.get("value") == Value::Number(1.0));
    index
        && init
            .node("object")
            .is_some_and(|object| object.is("Identifier") && is_state_tuple(scopes, object))
}

fn is_state_setter_definition(scopes: &Scopes, definition: &Def) -> bool {
    let declarator = definition.node;
    if !declarator.is("VariableDeclarator") {
        return false;
    }
    match declarator.node("id").filter(|id| id.is("ArrayPattern")) {
        Some(pattern) => {
            pattern.list("elements").get(1).copied().flatten() == Some(definition.name)
                && is_use_state_call(scopes, declarator.node("init"))
        }
        None => is_setter_index_access(scopes, declarator.node("init")),
    }
}

fn is_state_setter_call(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("Identifier")) else {
        return false;
    };
    defs_of(scopes, callee).is_some_and(|definitions| {
        definitions
            .iter()
            .any(|definition| is_state_setter_definition(scopes, definition))
    })
}

fn declared_name(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    let declarator = function
        .parent()
        .filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(function))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

/// `variableNamed` from the declared name: inside a `catch` clause that declares the name, the clause's parameter.
fn is_called_synchronously_in(scopes: &Scopes, function: Node, effect: Node) -> bool {
    let Some(name) = declared_name(function) else {
        return false;
    };
    let Some(variable) = variable_of(scopes, name) else {
        return false;
    };
    let references = match catching_clause(scopes, variable, name) {
        Some(clause) => scopes
            .references_with_types(variable)
            .into_iter()
            .filter(|reference| clause.contains(reference.identifier))
            .collect(),
        None => references_of(scopes, variable),
    };
    references
        .into_iter()
        .filter_map(|reference| called_by(reference.identifier))
        .any(|call| enclosing_function(call) == Some(effect))
}

fn owning_effect<'s>(scopes: &Scopes<'_, 's>, function: Node<'s>) -> Option<Node<'s>> {
    if is_effect_callback(scopes, function) {
        return Some(function);
    }
    if function.flag("async") || function.flag("generator") {
        return None;
    }
    let outer = enclosing_function(function)?;
    (is_effect_callback(scopes, outer) && is_called_synchronously_in(scopes, function, outer)).then_some(outer)
}

fn is_fixed_value(node: Option<Node>) -> bool {
    let Some(node) = node else { return false };
    match node.kind() {
        "Literal" => true,
        "TemplateLiteral" => node.list("expressions").is_empty(),
        "ArrayExpression" => node.list("elements").is_empty(),
        "ObjectExpression" => node.list("properties").is_empty(),
        "Identifier" => node.name().as_deref() == Some("undefined"),
        "UnaryExpression" => node.node("argument").is_some_and(|argument| argument.is("Literal")),
        _ => false,
    }
}

fn is_named(node: Option<Node>, names: &[&str]) -> bool {
    name_of(node).is_some_and(|name| names.contains(&name.as_str()))
}

fn is_storage(scopes: &Scopes, node: Node) -> bool {
    if node.is("Identifier") {
        return is_named(Some(node), &STORAGE_NAMES) && defs_of(scopes, node).unwrap_or_default().is_empty();
    }
    node.is("MemberExpression")
        && !node.flag("computed")
        && is_named(node.node("property"), &STORAGE_NAMES)
        && node
            .node("object")
            .is_some_and(|object| object.is("Identifier") && is_named(Some(object), &GLOBAL_OBJECTS))
}

fn message(scopes: &Scopes, call: Node, effect_call: Node) -> &'static str {
    let value = argument(call, 0);
    if value.is_some_and(|value| value.descendants().into_iter().any(|node| is_storage(scopes, node))) {
        return STORAGE;
    }
    let listed = argument(effect_call, 1).is_some_and(|dependencies| dependencies.is("ArrayExpression"));
    if listed && is_fixed_value(value) {
        RESET
    } else {
        DERIVED
    }
}

const SIDE_EFFECTS: [&str; 10] = [
    "addEventListener",
    "dispatch",
    "fetch",
    "observe",
    "postMessage",
    "requestAnimationFrame",
    "setInterval",
    "setTimeout",
    "start",
    "subscribe",
];
const SIDE_EFFECT_VERBS: [&str; 12] = [
    "connect",
    "dispatch",
    "fetch",
    "load",
    "observe",
    "open",
    "post",
    "request",
    "send",
    "start",
    "subscribe",
    "track",
];

/// A call that starts work outside React before the setter: a request, a timer, a subscription, a dispatch.
fn is_side_effect(scopes: &Scopes, call: Node) -> bool {
    let name = call.node("callee").and_then(super::callee_name).unwrap_or_default();
    !is_state_setter_call(scopes, call)
        && (SIDE_EFFECTS.contains(&name.as_str()) || SIDE_EFFECT_VERBS.iter().any(|verb| prefixed(&name, verb)))
}

/// Not in React's guidance as the rule first read it: a setter fed a DOM measurement, or one that runs after the
/// effect started a request, timer or subscription, follows an external system.
fn syncs_external(scopes: &Scopes, call: Node, effect: Node) -> bool {
    if argument(call, 0).is_some_and(reads_dom) {
        return true;
    }
    effect.descendants().into_iter().any(|other| {
        other.is("CallExpression")
            && other.start() < call.start()
            && !other.contains(call)
            && is_side_effect(scopes, other)
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view
        .nodes()
        .filter(|node| node.is("CallExpression") && is_state_setter_call(scopes, *node))
    {
        let effect = enclosing_function(node).and_then(|function| owning_effect(scopes, function));
        let Some(effect_call) = effect
            .and_then(|effect| effect.parent())
            .filter(|call| !runs_once(*call))
        else {
            continue;
        };
        if effect.is_some_and(|effect| syncs_external(scopes, node, effect)) {
            continue;
        }
        found.push((node, message(scopes, node, effect_call)));
    }
    for (node, text) in found {
        context.report_range(RULE, node.start(), Some(node.end()), text.into());
    }
}
