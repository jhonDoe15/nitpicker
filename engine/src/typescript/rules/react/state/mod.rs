//! The state rules: `react-no-stale-state-update` and `react-pure-state-updater`, with the `useState` and
//! `useReducer` pairs of `support/state-pairs.mts` they share.
pub mod collections;
pub mod pure_updater;
pub mod stale_update;

use crate::typescript::rules::react::{hook_name, names::unwrapped};
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const SETTER_INDEX: usize = 1;

/// `SetterPair`: the hook a setter comes from, its call, and the variable holding the state.
pub struct SetterPair<'s> {
    pub hook: &'static str,
    pub call: Node<'s>,
    pub state: Option<SymbolId>,
}

fn state_hook(scopes: &Scopes, call: Node) -> Option<&'static str> {
    match hook_name(scopes, call.node("callee")?)?.as_str() {
        "useState" => Some("useState"),
        "useReducer" => Some("useReducer"),
        _ => None,
    }
}

/// `setterPair`: the pair when the callee names the second element of an array pattern that a state hook fills.
pub fn setter_pair<'s>(scopes: &Scopes<'_, 's>, callee: Node<'s>) -> Option<SetterPair<'s>> {
    if !callee.is("Identifier") {
        return None;
    }
    let definition = defs(scopes, callee).into_iter().next().filter(|definition| definition.kind == DefKind::Variable)?;
    let declarator = definition.node;
    let init = Some(unwrapped(declarator.node("init")?)).filter(|init| init.is("CallExpression"))?;
    let pattern = declarator.node("id").filter(|id| id.is("ArrayPattern"))?;
    let elements = pattern.list("elements");
    let hook = state_hook(scopes, init)?;
    let index = elements.iter().position(|element| *element == Some(definition.name))?;
    if index != SETTER_INDEX {
        return None;
    }
    let state = elements.first().copied().flatten().filter(|element| element.is("Identifier")).and_then(|element| variable_of(scopes, element));
    Some(SetterPair { hook, call: init, state })
}
