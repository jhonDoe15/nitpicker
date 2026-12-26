//! The `useEffectEvent` half of `RulesOfHooks.ts`: the functions it makes, and the messages for using one outside
//! an effect.
use super::names::is_use_effect_event;
use crate::typescript::rules::react_hooks::scopes::{Kind, Tree};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

/// `useEffectEventError`.
pub fn message(function: Option<&str>, called: bool) -> String {
    match function {
        None => "React Hook \"useEffectEvent\" can only be called at the top level of your component. It cannot be passed down.".to_string(),
        Some(name) => {
            let tail = if called { "" } else { " It cannot be assigned to a variable or passed down." };
            format!("`{name}` is a function created with React Hook \"useEffectEvent\", and can only be called from Effects and Effect Events in the same component.{tail}")
        }
    }
}

/// The name a declarator binds to a `useEffectEvent(...)` call.
fn effect_event_name(declarator: Node) -> Option<Node> {
    let init = declarator.node("init").filter(|init| init.is("CallExpression"))?;
    init.node("callee").filter(|callee| is_use_effect_event(*callee))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

/// `recordAllUseEffectEventFunctions` for the scope of `function`: every other use of a name the function's own
/// scope binds to a `useEffectEvent(...)` call.
pub fn record<'s>(scopes: &Scopes<'_, 's>, tree: Tree, function: Node<'s>, found: &mut HashSet<u32>) {
    for declarator in function.subtree().filter(|node| node.is("VariableDeclarator")) {
        let Some(name) = effect_event_name(declarator) else {
            continue;
        };
        let from = tree.scope_of(name);
        if from.kind != Kind::Function || from.block != function {
            continue;
        }
        let Some(symbol) = scopes.variable_named(name) else {
            continue;
        };
        found.extend(
            scopes
                .references(symbol)
                .iter()
                .filter(|reference| reference.identifier != name)
                .map(|reference| reference.identifier.index),
        );
    }
}
