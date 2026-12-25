//! `signal-scope.mts` without types: the parameters in scope that are named like an abort signal.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::symbol_references;
use crate::typescript::rules::support::scope::{DefKind, Reference, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const UNTYPED_NAMES: &[&str] = &["signal", "abortSignal"];
const FUNCTIONS: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

/// A parameter that stands for the abort signal of its function.
pub struct Signal {
    pub symbol: SymbolId,
    pub name: String,
}

fn binding_identifiers<'v>(pattern: Node<'v>, found: &mut Vec<Node<'v>>) {
    match pattern.kind() {
        "Identifier" => found.push(pattern),
        "ObjectPattern" => {
            for property in pattern.nodes("properties") {
                let inner = if property.is("Property") {
                    property.node("value")
                } else {
                    Some(property)
                };
                if let Some(inner) = inner {
                    binding_identifiers(inner, found);
                }
            }
        }
        "ArrayPattern" => {
            for element in pattern.list("elements").into_iter().flatten() {
                binding_identifiers(element, found);
            }
        }
        "AssignmentPattern" => {
            if let Some(left) = pattern.node("left") {
                binding_identifiers(left, found);
            }
        }
        "RestElement" => {
            if let Some(argument) = pattern.node("argument") {
                binding_identifiers(argument, found);
            }
        }
        "TSParameterProperty" => {
            if let Some(parameter) = pattern.node("parameter") {
                binding_identifiers(parameter, found);
            }
        }
        _ => {}
    }
}

fn is_signal_variable(scopes: &Scopes, symbol: SymbolId) -> bool {
    let mut definitions = scopes.defs(symbol);
    definitions.sort_by_key(|definition| (definition.kind != DefKind::Parameter, definition.name.start()));
    let Some(definition) = definitions.first() else {
        return false;
    };
    definition.kind == DefKind::Parameter
        && definition.name.is("Identifier")
        && definition.name.node("typeAnnotation").is_none()
        && definition
            .name
            .name()
            .is_some_and(|name| UNTYPED_NAMES.contains(&name.as_ref()))
}

/// `signalsInScope`: the signal variables of the functions around a node, the nearest function first.
pub fn signals_in_scope(scopes: &Scopes, node: Node) -> Vec<Signal> {
    let mut found: Vec<Signal> = Vec::new();
    for function in node.ancestors().filter(|ancestor| FUNCTIONS.contains(&ancestor.kind())) {
        let mut names = Vec::new();
        for parameter in function.nodes("params") {
            binding_identifiers(parameter, &mut names);
        }
        for identifier in names {
            let Some(symbol) = scopes.variable_named(identifier) else {
                continue;
            };
            if found.iter().all(|signal| signal.symbol != symbol) && is_signal_variable(scopes, symbol) {
                found.push(Signal {
                    symbol,
                    name: scopes.name(symbol).to_string(),
                });
            }
        }
    }
    found
}

/// `variable.references` of a signal.
pub fn references_of<'v>(env: Env<'_, '_, 'v>, anchor: Node<'v>, signal: &Signal) -> Vec<Reference<'v>> {
    symbol_references(env, anchor, signal.symbol)
}
