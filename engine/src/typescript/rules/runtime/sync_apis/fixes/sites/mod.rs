//! `isSafeAsyncSite` (`async-site.mts`): a pause at the call changes nothing the code around it relies on.
pub mod await_text;
pub mod descriptor;
mod stampede;

use super::super::contexts::is_directly_in;
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::support::nodes::{enclosing_function, holds, is_called, name_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use stampede::is_stampede;

const LISTENER_METHODS: &[&str] = &[
    "on",
    "once",
    "addListener",
    "prependListener",
    "prependOnceListener",
    "addEventListener",
];
/// Events after which the process or page ends without waiting for a promise.
const FINAL_EVENTS: &[&str] = &[
    "exit",
    "beforeExit",
    "SIGINT",
    "SIGTERM",
    "SIGHUP",
    "SIGBREAK",
    "uncaughtException",
    "beforeunload",
    "unload",
    "pagehide",
];
const CLASS_INITIALIZERS: &[&str] = &["PropertyDefinition", "AccessorProperty", "StaticBlock", "Decorator"];

fn name_binding(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    function
        .parent()
        .filter(|parent| parent.is("VariableDeclarator"))
        .and_then(|declarator| declarator.node("id"))
        .filter(|id| id.is("Identifier"))
}

/// The uses of the function by its name.
fn uses_of<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>) -> Vec<Node<'v>> {
    let Some(symbol) = name_binding(function).and_then(|binding| scopes.variable_named(binding)) else {
        return Vec::new();
    };
    let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    let references = scopes.references_with_types(symbol).into_iter();
    references
        .map(|reference| reference.identifier)
        .filter(|identifier| !names.contains(identifier))
        .collect()
}

fn registers_final_listener(node: Node) -> bool {
    let Some(call) = node.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let arguments = call.nodes("arguments");
    let method = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
        .and_then(|callee| name_of(callee.node("property")));
    arguments.contains(&node)
        && method.is_some_and(|method| LISTENER_METHODS.contains(&method.as_str()))
        && string_value(arguments.first().copied()).is_some_and(|event| FINAL_EVENTS.contains(&event.as_str()))
}

fn handles_final_event<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>) -> bool {
    std::iter::once(function)
        .chain(uses_of(scopes, function))
        .any(registers_final_listener)
}

fn is_called_from_final_handler<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>) -> bool {
    uses_of(scopes, function)
        .into_iter()
        .filter(|node| is_called(*node))
        .filter_map(enclosing_function)
        .any(|caller| handles_final_event(scopes, caller))
}

pub fn is_safe_async_site<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>, function: Node<'v>) -> bool {
    let in_body = function.node("body").is_some_and(|body| holds(body, call));
    let in_initializer = call
        .ancestors()
        .take_while(|ancestor| *ancestor != function)
        .any(|ancestor| CLASS_INITIALIZERS.contains(&ancestor.kind()));
    function.flag("async")
        && is_directly_in(call, function)
        && in_body
        && !in_initializer
        && !handles_final_event(scopes, function)
        && !is_called_from_final_handler(scopes, function)
        && !is_stampede(scopes, call, function)
}
