//! A plain assignment that writes back a value saved from the same place (`const saved = process.env.MODE;` then
//! `process.env.MODE = saved;` after an `await`) restores it instead of updating it from an outdated read.
use super::filter::{ANY_KEY, chain_path, unwrapped};
use super::references::References;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

/// Whether the assignment writes a variable whose every write saved the place the assignment writes.
pub fn restores_saved_value(assignment: Node, references: &References) -> bool {
    let (Some(left), Some(right)) = (assignment.node("left"), assignment.node("right")) else {
        return false;
    };
    let Some(target) = chain_path(left).filter(|path| path.iter().all(|key| key != ANY_KEY)) else {
        return false;
    };
    let saved = unwrapped(right);
    let Some(name) = saved.is("Identifier").then(|| saved.name()).flatten() else {
        return false;
    };
    let scopes = references.scopes;
    let Some(symbol) = scopes.find_by_name(&name, saved) else {
        return false;
    };
    let mut values = Vec::new();
    let definitions = scopes.defs(symbol);
    for definition in &definitions {
        let declarator = definition
            .name
            .parent()
            .filter(|parent| parent.is("VariableDeclarator") && parent.node("id") == Some(definition.name));
        match declarator.filter(|_| definition.kind == DefKind::Variable) {
            Some(declarator) => values.extend(declarator.node("init")),
            None => return false,
        }
    }
    for reference in scopes.references(symbol).into_iter().filter(|reference| {
        reference.write
            && definitions
                .iter()
                .all(|definition| definition.name != reference.identifier)
    }) {
        let holder = reference
            .identifier
            .parent()
            .filter(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(reference.identifier));
        match holder.filter(|holder| holder.text("operator").as_deref() == Some("=")) {
            Some(holder) => values.extend(holder.node("right")),
            None => return false,
        }
    }
    !values.is_empty()
        && values
            .into_iter()
            .all(|value| chain_path(value).as_ref() == Some(&target))
}
