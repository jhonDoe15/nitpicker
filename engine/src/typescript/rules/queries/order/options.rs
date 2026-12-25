//! `order/query-options.mts`: the page keys (`take`, `skip`, `cursor`, `limit`, `offset`) of a find call's
//! options, and of the relations it loads, that have no order key beside them.
use super::uses::{is_one_related_row, is_order_free_find, named_options};
use crate::typescript::rules::queries::libraries::{Library, QueryScope};
use crate::typescript::rules::queries::mongoose_models::unsorted_model_option;
use crate::typescript::rules::security_values::{member_name, static_key, unwrapped};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

const PAGE_KEYS: [&str; 5] = ["take", "skip", "cursor", "limit", "offset"];
const ORDER_KEYS: [&str; 4] = ["orderBy", "order", "sort", "sortBy"];
const FIND_MANY_KEYS: [&str; 10] = [
    "cacheStrategy",
    "columns",
    "distinct",
    "extras",
    "include",
    "omit",
    "relationLoadStrategy",
    "select",
    "where",
    "with",
];
const NESTED_KEYS: [&str; 3] = ["include", "select", "with"];
const MAX_NESTING: usize = 3;
const ORM_FINDERS: [&str; 4] = ["find", "findAndCount", "findAll", "findAndCountAll"];

static ORM_MODULES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:typeorm|@nestjs/typeorm|sequelize|sequelize-typescript|@sequelize/core|@nestjs/sequelize|@mikro-orm/[^\n\r\x{2028}\x{2029}]+)$").expect("pattern")
});

fn object(node: Option<Node>) -> Option<Node> {
    node.filter(|node| node.is("ObjectExpression"))
}

fn properties(object: Node) -> Vec<Node> {
    object
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("Property"))
        .collect()
}

/// `hasOtherKeys`: a key that no `findMany` of Prisma or Drizzle takes.
fn has_other_keys(object: Node) -> bool {
    let known = |key: &str| PAGE_KEYS.contains(&key) || ORDER_KEYS.contains(&key) || FIND_MANY_KEYS.contains(&key);
    properties(object)
        .into_iter()
        .any(|property| !static_key(property).is_some_and(|key| known(&key)))
}

/// `unorderedPage`: the last property of the first page key, when the object has no order key and no spread.
fn unordered_page(object: Node) -> Option<Node> {
    if object
        .nodes("properties")
        .iter()
        .any(|property| !property.is("Property"))
    {
        return None;
    }
    let keyed: Vec<(String, Node)> = properties(object)
        .into_iter()
        .filter_map(|property| static_key(property).map(|key| (key, property)))
        .collect();
    let mut keys: Vec<&str> = Vec::new();
    for (key, _) in &keyed {
        if !keys.contains(&key.as_str()) {
            keys.push(key);
        }
    }
    let page = keys.iter().find(|key| PAGE_KEYS.contains(key))?;
    if keys.iter().any(|key| ORDER_KEYS.contains(key)) {
        return None;
    }
    keyed
        .iter()
        .rfind(|(key, _)| key == page)
        .map(|(_, property)| *property)
}

/// `nestedRelations`: the options of each relation an object loads, with the names that lead to it.
fn nested_relations<'s>(path: &[String], options: Node<'s>) -> Vec<(Vec<String>, Node<'s>)> {
    let loaded = properties(options)
        .into_iter()
        .filter(|property| static_key(*property).is_some_and(|key| NESTED_KEYS.contains(&key.as_str())));
    let relations = loaded
        .filter_map(|property| object(property.node("value").map(unwrapped)))
        .flat_map(properties);
    let named = relations.filter_map(|relation| {
        let name = static_key(relation).unwrap_or_default();
        Some(([path, &[name]].concat(), object(relation.node("value").map(unwrapped))?))
    });
    named.collect()
}

fn relation_pages<'s>(options: Node<'s>, one_row: impl Fn((&[String], Node<'s>)) -> bool) -> Vec<Node<'s>> {
    let mut pending = nested_relations(&[], options);
    let mut pages = Vec::new();
    let mut at = 0;
    while let Some((path, relation)) = pending.get(at).cloned() {
        at += 1;
        pages.extend(unordered_page(relation).filter(|_| !one_row((&path, relation))));
        if path.len() <= MAX_NESTING {
            pending.extend(nested_relations(&path, relation));
        }
    }
    pages
}

fn uses_orm(scope: &QueryScope) -> bool {
    scope.module.sources().any(|source| ORM_MODULES.is_match(source)) || scope.has(Library::QueryBuilder)
}

/// `unorderedOptionPages`: the unordered page keys of a find call's option objects.
pub fn unordered_option_pages<'s>(scope: &QueryScope<'_, '_, 's>, path: &Path, call: Node<'s>) -> Vec<Node<'s>> {
    let callee = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression"));
    let name = callee.and_then(member_name);
    let name = name.as_deref();
    let top_level =
        name == Some("findMany") || (name.is_some_and(|name| ORM_FINDERS.contains(&name)) && uses_orm(scope));
    if !(top_level || name.is_some_and(|name| name.starts_with("find"))) {
        return Vec::new();
    }
    let module = &scope.module;
    let objects = call.nodes("arguments").into_iter().filter_map(|argument| {
        object(if top_level {
            named_options(module.scopes, argument)
        } else {
            Some(unwrapped(argument))
        })
    });
    let pages = objects.flat_map(|object| {
        let own = top_level && !(name == Some("findMany") && has_other_keys(object));
        let page = if own { unordered_page(object) } else { None };
        page.filter(|_| !is_order_free_find(scope, path, call, object))
            .into_iter()
            .chain(relation_pages(object, |relation| {
                is_one_related_row(scope, path, call, relation)
            }))
    });
    pages.chain(unsorted_model_option(module, call)).collect()
}
