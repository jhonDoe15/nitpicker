//! `tables/changes.mts`: whether anything adds to a list, takes from it or orders it anew, under any of its names.
use super::super::lookup::read_only::is_assignment_target;
use super::super::lookup::written::growth::handed_on::{names_given, part_above};
use super::super::runs::{eslint_references, method_call_on};
use crate::typescript::rules::repeated_runs::outer_of;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const MAX_NAMES: usize = 50;
const CHANGING: &[&str] =
    &["add", "clear", "copyWithin", "delete", "fill", "pop", "push", "reverse", "set", "shift", "sort", "splice", "unshift"];

fn changes(node: Node) -> bool {
    let Some(used) = method_call_on(node) else { return is_assignment_target(node) };
    match used.member {
        Some(member) => is_assignment_target(member) || is_assignment_target(node),
        None => used.name.is_some_and(|name| CHANGING.contains(&name.as_str())),
    }
}

fn uses_of<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId) -> Vec<Node<'v>> {
    let declared: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    eslint_references(scopes, symbol).into_iter().map(|reference| reference.identifier).filter(|used| !declared.contains(used)).collect()
}

/// `changesWithin`: looks at the uses of the name in the given code, and at every use of the names it is handed on to.
pub fn changes_within<'v>(scopes: &Scopes<'_, 'v>, name: Node<'v>, code: Option<Node<'v>>) -> bool {
    let Some(start) = variable_of(scopes, name) else { return false };
    let mut names = vec![start];
    let mut next = 0;
    while let Some(symbol) = names.get(next).copied() {
        let inside = |used: &Node<'v>| next > 0 || code.is_none_or(|code| code.contains(*used));
        let used: Vec<Node> = uses_of(scopes, symbol).into_iter().filter(inside).collect();
        let parts: Vec<Node> = used.into_iter().flat_map(|used| std::iter::successors(Some(used), |node| part_above(*node))).collect();
        if names.len() > MAX_NAMES || parts.iter().copied().any(changes) {
            return true;
        }
        for given in parts.into_iter().flat_map(|part| names_given(scopes, outer_of(part))) {
            if let Some(symbol) = variable_of(scopes, given).filter(|symbol| !names.contains(symbol)) {
                names.push(symbol);
            }
        }
        next += 1;
    }
    false
}
