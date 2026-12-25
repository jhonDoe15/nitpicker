//! `arrays/element-types.mts`: lists whose items have an enum or a union of literals as their type.
use super::bounds::same_values_source;
use super::sources::chunks::const_init;
use crate::typescript::rules::security_values::unwrapped;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::declared::types::has_choice_items;
use crate::typescript::rules::support::view::Node;

const MAX_SOURCES: usize = 6;

/// `isListOfChoices`: few values of the list can differ, by the type it is declared with.
pub fn is_list_of_choices<'s>(module: Module<'_, '_, 's>, list: Node<'s>) -> bool {
    let mut node = unwrapped(list);
    for _ in 0..MAX_SOURCES {
        if has_choice_items(module, node) {
            return true;
        }
        let next = if node.is("Identifier") {
            const_init(module.scopes, node)
        } else {
            same_values_source(node)
        };
        let Some(next) = next else { return false };
        node = next;
    }
    false
}
