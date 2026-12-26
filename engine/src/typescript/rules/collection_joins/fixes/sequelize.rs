//! `sequelize-separate.mts`: `separate: true` on every to-many include but the first.
use super::associations::is_has_many;
use super::options::{avoids_relations, has_only_keys, value_of};
use super::{Joins, Query};
use crate::typescript::rules::Context;
use crate::typescript::rules::collection_joins::relation_types::{name_of, result_entity};
use crate::typescript::rules::collection_joins::sequelize_includes::TopInclude;
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::security_values::{is_true, member_name};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{adding_property, is_plain_object, key_name, text_of};
use crate::typescript::rules::support::view::Node;

const KEYS: &[&str] = &["include", "where", "limit", "offset", "distinct", "order"];
const ENTRY_KEYS: &[&str] = &["model", "as", "association"];
const HOOKS: &[&str] = &[
    "beforeFind",
    "BeforeFind",
    "addHook(",
    "afterFind",
    "AfterFind",
    "defaultScope",
];

/// The name is a column of the table itself, no path to another one.
fn is_own_column(name: &str) -> bool {
    !name.contains(['.', '$'])
}

fn is_column(item: Option<Node>) -> bool {
    item.filter(|item| item.is("Literal"))
        .and_then(|item| string_value(Some(item)))
        .is_some_and(|name| is_own_column(&name))
}

fn is_column_order(order: Option<Node>) -> bool {
    let is_entry = |item: &Option<Node>| match item {
        Some(list) if list.is("ArrayExpression") => list.list("elements").into_iter().all(is_column),
        item => is_column(*item),
    };
    order.is_none_or(|order| order.is("ArrayExpression") && order.list("elements").iter().all(is_entry))
}

fn is_plain_where(filter: Option<Node>) -> bool {
    filter.is_none_or(|filter| {
        is_plain_object(Some(filter))
            && filter
                .nodes("properties")
                .into_iter()
                .all(|property| key_name(property).is_some_and(|key| is_own_column(&key)))
    })
}

/// A `findAndCountAll` counts the joined rows unless it counts distinct ones.
fn counts_distinct(query: Query) -> bool {
    let callee = query.call.node("callee").filter(|callee| callee.is("MemberExpression"));
    callee.and_then(member_name).as_deref() != Some("findAndCountAll")
        || value_of(query.options, "distinct").is_some_and(is_true)
}

fn include_array<'v>(query: Query<'_, 'v>) -> Option<Node<'v>> {
    let options = query.options;
    let filter = value_of(options, "where");
    let plain = query.has_own_options()
        && has_only_keys(options, KEYS)
        && is_plain_where(filter)
        && avoids_relations(filter, &[])
        && is_column_order(value_of(options, "order"))
        && counts_distinct(query);
    value_of(options, "include").filter(|include| plain && include.is("ArrayExpression"))
}

fn entry_edit(context: &Context, entry: Node) -> Option<Edit> {
    let text = text_of(context, entry);
    let replaced = |key: &str| {
        Some(Edit::replace(
            entry.start(),
            entry.end(),
            format!("{{ {key}: {text}, separate: true }}"),
        ))
    };
    match entry.kind() {
        "Literal" => replaced("association"),
        "Identifier" | "MemberExpression" => replaced("model"),
        "ObjectExpression" if has_only_keys(entry, ENTRY_KEYS) => adding_property(context, entry, "separate: true"),
        _ => None,
    }
}

/// The to-many includes after the first, each known as a `hasMany` of the owner.
fn separated<'v>(joins: &Joins, owner: &str, query: Query, includes: &[TopInclude<'v>]) -> Option<Vec<Node<'v>>> {
    let joined = &query.join.joined.0;
    if joined.iter().any(|(name, _)| name.contains('.')) {
        return None;
    }
    joined
        .iter()
        .filter(|(_, many)| *many)
        .skip(1)
        .map(|(name, _)| {
            let include = includes.iter().find(|include| include.name == *name)?;
            (include.many && is_has_many(&mut joins.types.borrow_mut(), owner, name)).then_some(include.entry)
        })
        .collect()
}

pub fn separate_fix<'v>(context: &Context, joins: &Joins<'_, '_, 'v>, query: Query<'_, 'v>) -> Option<Vec<Edit>> {
    let include = include_array(query)?;
    if joins.types.borrow_mut().project_mentions(HOOKS) {
        return None;
    }
    let owner = result_entity(&mut joins.types.borrow_mut(), query.call)?;
    let owner_name = name_of(&mut joins.types.borrow_mut(), &owner)?;
    let includes = joins.top_level_includes(&owner, query.options);
    if includes.iter().any(|each| each.entry.parent() != Some(include)) {
        return None;
    }
    let entries = separated(joins, &owner_name, query, &includes)?;
    entries.into_iter().map(|entry| entry_edit(context, entry)).collect()
}
