//! `lookups/case-keys.mts`: the case a normalized key was put in, and the literal keys a collection holds.
use crate::typescript::rules::patterns::syntax::{resolve_constant, string_value, unwrapped};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Casing {
    Lower,
    Upper,
}

impl Casing {
    pub fn word(self) -> &'static str {
        if self == Casing::Lower { "lower" } else { "upper" }
    }
}

pub struct Normalized<'v> {
    pub casing: Casing,
    pub inner: Node<'v>,
}

/// `normalizedKey`: `x.toLowerCase()` and its relatives, with the casing and the `x` they normalize.
pub fn normalized_key(node: Node) -> Option<Normalized> {
    let call = unwrapped(node);
    let callee = call.node("callee").filter(|_| call.is("CallExpression"))?;
    if !callee.is("MemberExpression") {
        return None;
    }
    let property = callee
        .node("property")
        .filter(|property| !callee.flag("computed") && property.is("Identifier"))?;
    let casing = match property.name()?.as_ref() {
        "toLowerCase" | "toLocaleLowerCase" => Casing::Lower,
        "toUpperCase" | "toLocaleUpperCase" => Casing::Upper,
        _ => return None,
    };
    Some(Normalized {
        casing,
        inner: callee.node("object")?,
    })
}

/// `hasCase`: whether the text changes when it is put in the casing.
pub fn has_case(text: &str, casing: Casing) -> bool {
    text != if casing == Casing::Lower {
        text.to_lowercase()
    } else {
        text.to_uppercase()
    }
}

fn literals_of(items: Vec<Option<Node>>) -> Option<Vec<String>> {
    items.into_iter().map(|item| string_value(item)).collect()
}

fn entry_key(entry: Option<Node>) -> Option<Node> {
    let entry = entry.filter(|entry| entry.is("ArrayExpression"))?;
    entry.list("elements").into_iter().next().flatten()
}

fn constructed(node: Node) -> Option<Vec<String>> {
    let callee = node.node("callee").filter(|callee| callee.is("Identifier"))?;
    let name = callee.name()?;
    if name != "Set" && name != "Map" {
        return None;
    }
    let first = node
        .list("arguments")
        .into_iter()
        .next()
        .flatten()
        .filter(|first| first.is("ArrayExpression"))?;
    let elements = first.list("elements");
    if name == "Map" {
        literals_of(elements.into_iter().map(entry_key).collect())
    } else {
        literals_of(elements)
    }
}

/// `literalKeys`: the string literals a collection is built from, when every key is one.
pub fn literal_keys<'v>(scopes: &Scopes<'_, 'v>, collection: Node<'v>) -> Option<Vec<String>> {
    let resolved = unwrapped(resolve_constant(scopes, collection));
    if resolved.is("ArrayExpression") {
        return literals_of(resolved.list("elements"));
    }
    if resolved.is("NewExpression") {
        constructed(resolved)
    } else {
        None
    }
}
