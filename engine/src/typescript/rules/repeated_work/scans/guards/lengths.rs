//! `guards/list-lengths.mts`: what is known of how long a list is.
use super::facts::{FALSY, Fact, facts_at};
use super::unchanged::may_change;
use crate::typescript::rules::repeated_runs::member_name;
use crate::typescript::rules::repeated_work::{plain, text_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

pub fn list_of(scopes: &Scopes, node: Node) -> Option<SymbolId> {
    let name = plain(node);
    if name.is("Identifier") {
        variable_of(scopes, name)
    } else {
        None
    }
}

fn measured(scopes: &Scopes, side: Node) -> Option<SymbolId> {
    let value = plain(side);
    let length = value.is("MemberExpression") && member_name(value).as_deref() == Some("length");
    value
        .node("object")
        .filter(|_| length)
        .and_then(|object| list_of(scopes, object))
}

/// `isKnownEmpty`.
pub fn is_known_empty(scopes: &Scopes, text: &str, fact: &Fact, list: SymbolId) -> bool {
    let left = measured(scopes, fact.left) == Some(list);
    let Some(right) = fact.right else {
        return fact.operator == FALSY && left;
    };
    let operator = fact.operator.as_str();
    left && matches!((operator, text_of(text, right)), ("===" | "<=", "0") | ("<", "1"))
        || measured(scopes, right) == Some(list)
            && matches!((text_of(text, fact.left), operator), ("0", "===" | ">=") | ("1", ">"))
}

/// How the first list's length compares to the second's.
fn comparison_of<'f>(scopes: &Scopes, fact: &'f Fact, [first, second]: [SymbolId; 2]) -> Option<&'f str> {
    let sides = (measured(scopes, fact.left)?, measured(scopes, fact.right?)?);
    if sides == (first, second) {
        return Some(&fact.operator);
    }
    match fact.operator.as_str() {
        "===" if sides == (second, first) => Some("==="),
        "<=" if sides == (second, first) => Some(">="),
        _ => None,
    }
}

/// `lengthsMatch`: whether a check says how the two lengths compare, in one of the ways asked for, and neither list
/// changed since.
pub fn lengths_match<'s>(
    scopes: &Scopes<'_, 's>,
    text: &str,
    [first, second]: [Node<'s>; 2],
    matching: &[&str],
    at: Node<'s>,
) -> bool {
    let (Some(left), Some(right)) = (list_of(scopes, first), list_of(scopes, second)) else {
        return false;
    };
    let lists = [left, right];
    facts_at(text, at).iter().any(|fact| {
        comparison_of(scopes, fact, lists).is_some_and(|operator| matching.contains(&operator))
            && !may_change(scopes, lists, fact.since)
    })
}
