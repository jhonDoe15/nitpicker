//! Conditions on a callback, read from the function written in the call or declared under its name in the same file.
use super::super::Facts;
use crate::typescript::rules::repeated_runs::is_function;
use crate::typescript::rules::repeated_work::is_global;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

#[derive(Clone, Copy)]
pub enum Callback<'v> {
    /// The global `Boolean`.
    Truthy,
    Function(Node<'v>),
}

/// The function a name always stands for: a function declaration or a `const` that starts as a function, never
/// written again.
pub fn declared_function<'v>(facts: Facts<'v>, name: Node<'v>) -> Option<Node<'v>> {
    let symbol = variable_of(facts.scopes, name)?;
    let definitions = facts.scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let written = facts
        .scopes
        .references(symbol)
        .iter()
        .any(|reference| reference.write && reference.identifier != definition.name);
    if written {
        return None;
    }
    match definition.kind {
        DefKind::FunctionName => Some(definition.node),
        DefKind::Variable if definition.node.node("id") == Some(definition.name) => {
            definition.node.node("init").filter(|init| is_function(*init))
        }
        _ => None,
    }
}

pub fn callback_of<'v>(facts: Facts<'v>, node: Node<'v>) -> Option<Callback<'v>> {
    if is_function(node) {
        return Some(Callback::Function(node));
    }
    if !node.is("Identifier") {
        return None;
    }
    if node.name().as_deref() == Some("Boolean") && is_global(facts.scopes, node) {
        return Some(Callback::Truthy);
    }
    declared_function(facts, node).map(Callback::Function)
}

/// The one expression a function answers with, when it does nothing else.
pub fn result_of(function: Node) -> Option<Node> {
    if function.flag("async") || function.flag("generator") {
        return None;
    }
    let body = function.node("body")?;
    if !body.is("BlockStatement") {
        return Some(body);
    }
    match body.nodes("body").as_slice() {
        [only] if only.is("ReturnStatement") => only.node("argument"),
        _ => None,
    }
}

pub fn takes_element_only(facts: Facts, node: Node) -> bool {
    match callback_of(facts, node) {
        Some(Callback::Truthy) => true,
        Some(Callback::Function(function)) => {
            let parameters = function.nodes("params");
            let element = parameters.first().is_none_or(|first| !first.is("RestElement"));
            element
                && parameters.len() < 2
                && !function
                    .subtree()
                    .any(|child| child.is("Identifier") && child.name().as_deref() == Some("arguments"))
        }
        None => false,
    }
}

pub fn reads_once(facts: Facts, node: Node) -> bool {
    let function = match callback_of(facts, node) {
        Some(Callback::Truthy) => return true,
        Some(Callback::Function(function)) => function,
        None => return false,
    };
    let parameters = function.nodes("params");
    let Some(parameter) = parameters.first() else {
        return true;
    };
    let Some(symbol) = variable_of(facts.scopes, *parameter).filter(|_| parameter.is("Identifier")) else {
        return false;
    };
    let reads: Vec<Node> = facts
        .scopes
        .references(symbol)
        .iter()
        .filter(|reference| !reference.as_type)
        .map(|reference| reference.identifier)
        .collect();
    reads.len() < 2
        && reads
            .iter()
            .all(|read| read.ancestors().find(|ancestor| is_function(*ancestor)) == Some(function))
}

pub fn is_no_guard(facts: Facts, node: Node) -> bool {
    let mut types = facts.types.borrow_mut();
    let Some(kind) = types.type_at(node.start(), node.end()) else {
        return false;
    };
    let signatures = types.call_signatures(&kind);
    !signatures.is_empty() && !signatures.iter().any(|signature| types.has_predicate(signature))
}
