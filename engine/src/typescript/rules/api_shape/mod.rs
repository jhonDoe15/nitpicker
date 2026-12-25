//! Rules about the shape of an API: booleans with a third state, inputs given two ways, second names kept for
//! compatibility.
pub mod compatibility_shim;
mod plural_inputs;
pub mod singular_and_plural;
pub mod tri_state_boolean;

use crate::typescript::rules::support::view::Node;

/// typescript-estree has no node for parentheses around a type.
pub fn bare_type(mut node: Node) -> Node {
    while node.is("TSParenthesizedType") {
        match node.node("typeAnnotation") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// Where typescript-estree starts an identifier: after its decorators, at the name, where oxc starts it at the first
/// decorator.
pub fn identifier_start(node: Node, text: &str) -> u32 {
    let Some(last) = node
        .nodes("decorators")
        .last()
        .copied()
        .filter(|_| node.is("Identifier"))
    else {
        return node.start();
    };
    let name = node.name().unwrap_or_default();
    let from = last.end() as usize;
    text.get(from..node.end() as usize)
        .and_then(|rest| rest.find(name.as_ref()))
        .map_or(node.start(), |at| (from + at) as u32)
}
