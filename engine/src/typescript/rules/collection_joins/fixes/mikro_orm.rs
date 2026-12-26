//! `mikro-strategy.mts`: `strategy: 'select-in'` in the options of a find that filters by no joined relation.
use super::Query;
use super::options::{avoids_relations, has_only_keys, option_accepts};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::adding_property;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::type_flags;
use std::cell::RefCell;

const KEYS: &[&str] = &["populate", "fields", "limit", "offset"];
const KEYLESS: u32 = type_flags::STRING_LIKE | type_flags::NUMBER_LIKE | type_flags::BIG_INT_LIKE;

/// A primary key or an entity class, which names no relation.
fn is_keyless_value(types: &mut Types, node: Node) -> bool {
    types
        .type_at(node.start(), node.end())
        .is_some_and(|kind| kind.flags & KEYLESS != 0 || types.signature_count(&kind, true) > 0)
}

pub fn strategy_fix(context: &Context, types: &RefCell<Types>, query: Query) -> Option<Edit> {
    let mut filters = query.call.nodes("arguments");
    if filters.pop() != Some(query.options) || !has_only_keys(query.options, KEYS) {
        return None;
    }
    let relations = query.relations();
    let mut types = types.borrow_mut();
    let safe = filters.into_iter().all(|filter| {
        if filter.is("ObjectExpression") {
            avoids_relations(Some(filter), &relations)
        } else {
            is_keyless_value(&mut types, filter)
        }
    });
    (safe && option_accepts(&mut types, query.options, "strategy", "select-in"))
        .then(|| adding_property(context, query.options, "strategy: 'select-in'"))
        .flatten()
}
