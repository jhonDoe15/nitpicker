//! `filter-values.mts`: the conditions a filter holds, with the field each one is about. Follows nested objects,
//! an object kept in a local variable, and the fields the same function gives that object before the query.
pub mod checks;
pub mod guards;
pub mod origins;
mod paths;

use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::{descendants, key_name, member_name};
use crate::typescript::rules::record_scope::ownership::enclosing_function;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use paths::{declaration_of, unwrapped};

const SKIPPED: [&str; 6] = ["NOT", "OR", "not", "isNot", "none", "notIn"];
const MODE: &str = "mode";
const AND: &str = "AND";
const OPERATORS: [&str; 17] = [
    "AND",
    "contains",
    "endsWith",
    "equals",
    "every",
    "gt",
    "gte",
    "has",
    "hasEvery",
    "hasSome",
    "in",
    "is",
    "lt",
    "lte",
    "search",
    "some",
    "startsWith",
];

#[derive(Clone)]
pub struct Value {
    pub key: String,
    pub node: At,
    /// `where.key` when the filter is kept in a variable.
    pub bound: Option<String>,
}

/// `whole`: the values are all the conditions the filter has.
pub struct Filter {
    pub values: Vec<Value>,
    pub whole: bool,
}

const UNKNOWN: Filter = Filter {
    values: Vec::new(),
    whole: false,
};

fn merged(parts: impl IntoIterator<Item = Filter>) -> Filter {
    let mut all = Filter {
        values: Vec::new(),
        whole: true,
    };
    for part in parts {
        all.values.extend(part.values);
        all.whole &= part.whole;
    }
    all
}

fn values_under(key: &str, written: &At) -> Filter {
    let node = unwrapped(written);
    if node.is(k::OBJECT_LITERAL_EXPRESSION) {
        return values_in(&node, key);
    }
    Filter {
        values: vec![Value {
            key: key.to_string(),
            node,
            bound: None,
        }],
        whole: true,
    }
}

fn values_of(property: &At, outer: &str) -> Option<Filter> {
    let assigned = property.is(k::PROPERTY_ASSIGNMENT);
    let name = property
        .child("name")
        .filter(|_| assigned || property.is(k::SHORTHAND_PROPERTY_ASSIGNMENT))?;
    let written = key_name(&name).filter(|written| !SKIPPED.contains(&written.as_str()))?;
    let value = if assigned { property.child("initializer")? } else { name };
    if written == MODE {
        return Some(merged([]));
    }
    if written == AND && value.is(k::ARRAY_LITERAL_EXPRESSION) {
        return Some(merged(
            value
                .listed("elements")
                .iter()
                .map(|element| values_under(outer, element)),
        ));
    }
    Some(values_under(
        if OPERATORS.contains(&written.as_str()) && !outer.is_empty() {
            outer
        } else {
            &written
        },
        &value,
    ))
}

fn values_in(filter: &At, outer: &str) -> Filter {
    merged(
        filter
            .listed("properties")
            .iter()
            .map(|property| values_of(property, outer).unwrap_or(UNKNOWN)),
    )
}

fn same_function(left: &At, right: &At) -> Option<At> {
    let owner = enclosing_function(left)?;
    enclosing_function(right).filter(|other| other.same(&owner))
}

fn writes_to(types: &mut Types, target: &At, name: &At) -> Filter {
    let Some(owner) = same_function(name, target) else {
        return UNKNOWN;
    };
    let mut parts = Vec::new();
    for node in descendants(&owner) {
        let assigns = node.is(k::BINARY_EXPRESSION)
            && node
                .child("operatorToken")
                .is_some_and(|token| token.is(k::EQUALS_TOKEN));
        if !assigns || node.table.end(node.index) > name.table.start(name.index) {
            continue;
        }
        let Some(left) = node.child("left").filter(|left| left.is(k::PROPERTY_ACCESS_EXPRESSION)) else {
            continue;
        };
        let Some(object) = left.child("expression").filter(|object| object.is(k::IDENTIFIER)) else {
            continue;
        };
        if !declaration_of(types, &object).is_some_and(|declared| declared.same(target)) {
            continue;
        }
        if let (Some(key), Some(right)) = (
            member_name(&left).filter(|key| !SKIPPED.contains(&key.as_str())),
            node.child("right"),
        ) {
            parts.push(values_under(&key, &right));
        }
    }
    let whole = parts.is_empty();
    Filter { whole, ..merged(parts) }
}

/// `filterValues`.
pub fn values_of_filter(types: &mut Types, written: &At) -> Filter {
    let filter = unwrapped(written);
    if filter.is(k::OBJECT_LITERAL_EXPRESSION) {
        return values_in(&filter, "");
    }
    let Some(name) = filter.identifier() else {
        return UNKNOWN;
    };
    let Some(target) = declaration_of(types, &filter).filter(|target| target.is(k::VARIABLE_DECLARATION)) else {
        return UNKNOWN;
    };
    let object = target.child("initializer").map(|initializer| unwrapped(&initializer));
    let Some(object) = object.filter(|object| object.is(k::OBJECT_LITERAL_EXPRESSION)) else {
        return UNKNOWN;
    };
    let later = writes_to(types, &target, &filter);
    let mut all = merged([values_in(&object, ""), later]);
    for value in &mut all.values {
        value.bound = Some(format!("{name}.{}", value.key));
    }
    all
}
