//! `typeorm-strategy.mts`: `relationLoadStrategy: 'query'` in the options of a find that reads a bounded number of
//! rows.
use super::Query;
use super::options::{avoids_relations, has_only_keys, is_eager_type, option_accepts, value_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::collection_joins::relation_types::{relation_named, result_entity};
use crate::typescript::rules::security_values::member_name;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::adding_property;
use crate::typescript::rules::typed::types::Types;
use std::cell::RefCell;

const FINDS: &[&str] = &["find", "findOne", "findOneOrFail", "findAndCount"];
const KEYS: &[&str] = &["relations", "where", "order", "take", "skip", "withDeleted"];

fn is_supported_find(query: Query) -> bool {
    let callee = query.call.node("callee").filter(|callee| callee.is("MemberExpression"));
    let bounded = |name: &str| name.starts_with("findOne") || value_of(query.options, "take").is_some();
    callee
        .and_then(member_name)
        .is_some_and(|name| FINDS.contains(&name.as_str()) && bounded(&name))
        && query.has_own_options()
        && has_only_keys(query.options, KEYS)
        && value_of(query.options, "relations").is_some()
}

/// The entity or one the paths lead to loads a relation by itself.
fn joins_eager_type(types: &mut Types, query: Query) -> bool {
    let Some(root) = result_entity(types, query.call) else {
        return false;
    };
    if is_eager_type(types, &root) {
        return true;
    }
    query.join.joined.0.iter().any(|(path, _)| {
        let mut owner = Some(root.clone());
        path.split('.').any(|segment| {
            owner = relation_named(types, owner.as_ref(), segment).and_then(|relation| relation.target);
            owner.as_ref().is_some_and(|target| is_eager_type(types, target))
        })
    })
}

pub fn strategy_fix(context: &Context, types: &RefCell<Types>, query: Query) -> Option<Edit> {
    let relations = query.relations();
    let clean = is_supported_find(query)
        && avoids_relations(value_of(query.options, "where"), &relations)
        && avoids_relations(value_of(query.options, "order"), &relations);
    if !clean {
        return None;
    }
    let mut types = types.borrow_mut();
    let loads_apart = !joins_eager_type(&mut types, query)
        && option_accepts(&mut types, query.options, "relationLoadStrategy", "query");
    loads_apart
        .then(|| adding_property(context, query.options, "relationLoadStrategy: 'query'"))
        .flatten()
}
