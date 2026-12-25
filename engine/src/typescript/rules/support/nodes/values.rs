//! The values that literals and templates hold.
use super::super::view::{Node, Value};
use std::borrow::Cow;

/// Whether the literal has the number as its value, a `bigint` one included.
pub fn is_number(node: Option<Node>, expected: f64) -> bool {
    node.is_some_and(|node| node.is("Literal") && node.get("value") == Value::Number(expected))
}

pub fn literal_value(node: Option<Node>) -> Value {
    node.filter(|node| node.is("Literal"))
        .map_or(Value::Null, |node| node.get("value"))
}

pub fn number_value(node: Option<Node>) -> Option<f64> {
    match node.filter(|node| node.is("Literal"))?.get("value") {
        Value::Number(value) => Some(value),
        _ => None,
    }
}

pub fn cooked_or_empty(quasi: Node) -> String {
    cooked(quasi).unwrap_or_default()
}

pub fn cooked(quasi: Node) -> Option<String> {
    held_text(quasi, "value", "cooked")
}

/// The source text of a template's piece.
pub fn raw_text(quasi: Node) -> Option<String> {
    held_text(quasi, "value", "raw")
}

/// A text of the object that a field of the node holds.
pub fn held_text(node: Node, field: &str, key: &str) -> Option<String> {
    match node.get(field) {
        Value::Node(index) => node.view.at(index).text(key).map(Cow::into_owned),
        _ => None,
    }
}

/// Whether a key is the name, bare or in quotes.
pub fn is_key(key: Node, name: &str) -> bool {
    if key.is("Identifier") {
        return key.name().as_deref() == Some(name);
    }
    key.is("Literal") && matches!(key.get("value"), Value::Text(..)) && key.text("value").as_deref() == Some(name)
}

/// The text of a template without placeholders.
pub fn only_quasi(template: Node, key: &str) -> Option<String> {
    let quasis = template.nodes("quasis");
    let [only] = quasis.as_slice() else { return None };
    held_text(*only, "value", key)
}

/// The last statement of a block, of the block that ends it and so on; the statement itself when it is no block.
pub fn last_statement(statement: Node) -> Node {
    let mut current = statement;
    while current.is("BlockStatement") {
        match current.nodes("body").last() {
            Some(last) => current = *last,
            None => break,
        }
    }
    current
}
