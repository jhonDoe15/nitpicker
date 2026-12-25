//! The names a `where` filter reads, and whether a name is still unset when the code that assigns it never ran.
use super::{in_setup, set_by_outer_setup};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::test_values::is_write;
use oxc_semantic::SymbolId;

const WRAPPERS: [&str; 4] = [
    "ChainExpression",
    "TSNonNullExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
];

fn property_named<'v>(object: Node<'v>, wanted: &str) -> Option<Node<'v>> {
    object
        .nodes("properties")
        .into_iter()
        .find(|property| {
            property.is("Property")
                && !property.flag("computed")
                && property
                    .node("key")
                    .and_then(|key| key.name())
                    .is_some_and(|name| name == wanted)
        })?
        .node("value")
}

fn constant_object<'v>(scopes: &Scopes<'_, 'v>, identifier: Node) -> Option<Node<'v>> {
    let definition = scopes.defs(scopes.referenced(identifier)?).into_iter().next()?;
    let constant = definition
        .node
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .is_some_and(|kind| kind == "const");
    definition
        .node
        .node("init")
        .filter(|init| constant && init.is("ObjectExpression"))
}

fn root(value: Node<'_>) -> Option<Node<'_>> {
    if WRAPPERS.contains(&value.kind()) {
        return value.node("expression").and_then(root);
    }
    if value.is("MemberExpression") {
        let mut link = value;
        while let Some(object) = link.node("object").filter(|object| object.is("MemberExpression")) {
            link = object;
        }
        return link
            .flag("optional")
            .then(|| link.node("object").and_then(root))
            .flatten();
    }
    value.is("Identifier").then_some(value)
}

fn collect<'v>(scopes: &Scopes<'_, 'v>, filter: Node<'v>, found: &mut Vec<(String, Node<'v>)>) {
    if filter.is("Identifier") {
        if let Some(object) = constant_object(scopes, filter) {
            collect(scopes, object, found);
        }
        return;
    }
    if !filter.is("ObjectExpression") {
        return;
    }
    for property in filter
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("Property"))
    {
        let Some(value) = property.node("value") else { continue };
        if value.is("ObjectExpression") {
            collect(scopes, value, found);
        } else if let Some(identifier) = root(value) {
            found.extend(identifier.name().map(|name| (name.into_owned(), identifier)));
        }
    }
}

pub fn filtered_names<'v>(scopes: &Scopes<'_, 'v>, argument: Node<'v>) -> Vec<(String, Node<'v>)> {
    let mut found = Vec::new();
    if let Some(filter) = property_named(argument, "where") {
        collect(scopes, filter, &mut found);
    }
    found
}

/// A `let` or `var` declared outside the teardown without a value, or as `undefined`, that only setup hooks and
/// tests assign, none of them the one-time setup of a suite around the teardown's.
pub fn unset_until_later(scopes: &Scopes, symbol: SymbolId, teardown: Node) -> bool {
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    let declared = definition
        .node
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .is_some_and(|kind| kind != "const");
    let bare = definition.kind == DefKind::Variable
        && declared
        && (definition.node.get("init") == Value::Null
            || definition
                .node
                .node("init")
                .is_some_and(|init| init.name().is_some_and(|name| name == "undefined")))
        && definition.node.node("id") == Some(definition.name);
    if !bare || teardown.contains(definition.node) {
        return false;
    }
    let writes: Vec<_> = scopes
        .references(symbol)
        .into_iter()
        .filter(|reference| is_write(reference) && reference.identifier != definition.name)
        .collect();
    !writes.is_empty()
        && writes
            .iter()
            .all(|write| !teardown.contains(write.identifier) && in_setup(write.identifier))
        && !writes
            .iter()
            .any(|write| set_by_outer_setup(write.identifier, teardown))
}
