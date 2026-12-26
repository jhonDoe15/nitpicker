//! `signal-scope.mts`: the variables in scope whose type is an abort signal, or without types the parameters that
//! are named like one.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::symbol_references;
use crate::typescript::rules::support::scope::{DefKind, Reference, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const UNTYPED_NAMES: &[&str] = &["signal", "abortSignal"];
/// A variable that holds an abort signal.
pub struct Signal {
    pub symbol: SymbolId,
    pub name: String,
}

fn is_signal_variable(scopes: &Scopes, symbol: SymbolId) -> bool {
    let mut definitions = scopes.defs(symbol);
    definitions.sort_by_key(|definition| (definition.kind != DefKind::Parameter, definition.name.start()));
    let Some(definition) = definitions
        .first()
        .filter(|definition| definition.name.is("Identifier"))
    else {
        return false;
    };
    if let Some(typed) = scopes.ask(|types| types.declares_abort_signal(definition.name)) {
        return typed;
    }
    definition.kind == DefKind::Parameter
        && definition.name.node("typeAnnotation").is_none()
        && definition
            .name
            .name()
            .is_some_and(|name| UNTYPED_NAMES.contains(&name.as_ref()))
}

/// `signalsInScope`: the signal variables around a node below the module's own, the nearest scope first.
pub fn signals_in_scope(scopes: &Scopes, node: Node) -> Vec<Signal> {
    let visible = scopes.visible_variables(node).into_iter().flatten();
    visible
        .filter(|symbol| is_signal_variable(scopes, *symbol))
        .map(|symbol| Signal {
            symbol,
            name: scopes.name(symbol).to_string(),
        })
        .collect()
}

/// `variable.references` of a signal.
pub fn references_of<'v>(env: Env<'_, '_, 'v>, anchor: Node<'v>, signal: &Signal) -> Vec<Reference<'v>> {
    symbol_references(env, anchor, signal.symbol)
}
