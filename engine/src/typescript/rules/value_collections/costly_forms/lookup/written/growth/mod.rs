//! `written/growth/growth.mts`: whether anything adds to a list, or sets it anew.
pub mod handed_on;

use super::super::super::runs::{eslint_references, method_call_on};
use super::super::read_only::is_assignment_target;
use crate::typescript::rules::repeated_runs::outer_of;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use handed_on::{names_given, part_above};
use oxc_semantic::SymbolId;

const MAX_NAMES: usize = 50;
const GROWING: &[&str] = &["push", "splice", "unshift"];

pub fn grows(node: Node) -> bool {
    let Some(method) = method_call_on(node) else { return false };
    if method.call.is_some() {
        return method.name.as_deref().is_some_and(|name| GROWING.contains(&name));
    }
    method.member.is_some_and(is_assignment_target)
}

fn uses_of<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId) -> Vec<Node<'v>> {
    let declared: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    eslint_references(scopes, symbol).into_iter().map(|reference| reference.identifier).filter(|used| !declared.contains(used)).collect()
}

fn is_grown_through_names(scopes: &Scopes, start: SymbolId) -> bool {
    let mut names = vec![start];
    let mut next = 0;
    while let Some(name) = names.get(next).copied() {
        next += 1;
        let parts: Vec<Node> = uses_of(scopes, name).into_iter().flat_map(|used| std::iter::successors(Some(used), |node| part_above(*node))).collect();
        if names.len() > MAX_NAMES || parts.iter().copied().any(grows) {
            return true;
        }
        for given in parts.into_iter().flat_map(|part| names_given(scopes, outer_of(part))) {
            if let Some(symbol) = variable_of(scopes, given).filter(|symbol| !names.contains(symbol)) {
                names.push(symbol);
            }
        }
    }
    false
}

/// `isGrownAnywhere`: through the name itself, a member of it, or another name for either.
pub fn is_grown_anywhere<'v>(scopes: &Scopes<'_, 'v>, name: Node<'v>) -> bool {
    let Some(symbol) = variable_of(scopes, name) else { return true };
    uses_of(scopes, symbol).into_iter().any(is_assignment_target) || is_grown_through_names(scopes, symbol)
}
