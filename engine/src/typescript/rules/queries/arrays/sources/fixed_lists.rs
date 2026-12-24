//! `arrays/sources/fixed-lists.mts`: lists whose size the code fixes, in this file or as a constant of another one.
use super::super::fixed::is_fixed_collection;
use super::super::grown::growths_of;
use super::chunk_callers::sole_definition;
use crate::typescript::rules::security_values::{member_name, resolve_constant, unwrapped};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const MAX_CHOICES: usize = 8;

static CONSTANT: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)*$").expect("pattern"));

/// `isFixedList`: whether the code fixes the size of the list, also when it picks one of several fixed lists.
pub fn is_fixed_list<'s>(scopes: &Scopes<'_, 's>, list: Node<'s>) -> bool {
    let mut choices = vec![list];
    let mut at = 0;
    while at < choices.len() {
        let name = unwrapped(choices[at]);
        if name.is("Identifier") && !growths_of(scopes, name).is_empty() {
            return false;
        }
        let Some(value) = resolve_constant(scopes, Some(name)).map(unwrapped) else { return false };
        at += 1;
        if value.is("ConditionalExpression") && choices.len() < MAX_CHOICES {
            choices.extend([value.node("consequent"), value.node("alternate")].into_iter().flatten());
        } else if !is_fixed_collection(scopes, value) {
            return false;
        }
    }
    true
}

/// `isImportedConstant`: whether `node` names a constant of another file, as in `ROLES` or `roles.ADMIN_ROLES`.
pub fn is_imported_constant<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    if node.is("MemberExpression") {
        return member_name(node).is_some_and(|name| CONSTANT.is_match(&name));
    }
    node.is("Identifier")
        && node.name().is_some_and(|name| CONSTANT.is_match(&name))
        && sole_definition(scopes, node).is_some_and(|definition| definition.kind == DefKind::ImportBinding)
}
