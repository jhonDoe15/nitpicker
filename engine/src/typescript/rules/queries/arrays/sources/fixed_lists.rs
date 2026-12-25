//! `arrays/sources/fixed-lists.mts`: lists whose size the code fixes, in this file or as a constant of another one.
use super::super::fixed::is_fixed_collection;
use super::super::grown::{growths_of, is_named_constant};
use super::chunk_callers::sole_definition;
use crate::typescript::rules::security_values::{resolve_constant, unwrapped};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const MAX_CHOICES: usize = 8;

/// `isFixedList`: whether the code fixes the size of the list, also when it picks one of several fixed lists.
pub fn is_fixed_list<'s>(scopes: &Scopes<'_, 's>, list: Node<'s>) -> bool {
    let mut choices = vec![list];
    let mut at = 0;
    while at < choices.len() {
        let name = unwrapped(choices[at]);
        if name.is("Identifier") && !growths_of(scopes, name).is_empty() {
            return false;
        }
        let Some(value) = resolve_constant(scopes, Some(name)).map(unwrapped) else {
            return false;
        };
        at += 1;
        if value.is("ConditionalExpression") && choices.len() < MAX_CHOICES {
            choices.extend(
                [value.node("consequent"), value.node("alternate")]
                    .into_iter()
                    .flatten(),
            );
        } else if !is_fixed_collection(scopes, value) {
            return false;
        }
    }
    true
}

/// `isImportedConstant`: whether `node` names a constant of another file, as in `ROLES` or `roles.ADMIN_ROLES`.
pub fn is_imported_constant<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    let imported = |name: Node<'s>| {
        name.is("Identifier")
            && sole_definition(scopes, name).is_some_and(|definition| definition.kind == DefKind::ImportBinding)
    };
    is_named_constant(node) && (node.is("MemberExpression") || imported(node))
}
