//! `typescript-views.mts` on the compiler's tree: walks in the plugin's orders and the small node views the
//! whole-program rules share.
use crate::typescript::rules::effects::views::At;
use crate::typescript::types::tables::kind as k;

/// `descendantsOf`: the node and everything under it, parents first, in source order.
pub fn descendants(root: &At) -> Vec<At> {
    at_all(root, root.table.descendants(root.index))
}
/// `descendants` of the given kinds alone.
pub fn descendants_of(root: &At, kinds: &[u32]) -> Vec<At> {
    at_all(root, of_kinds(root, root.table.descendants(root.index), kinds))
}
/// The plugin's queue walk, of the given kinds alone: the node, then its children, then their children, level by level.
pub fn breadth_first_of(root: &At, kinds: &[u32]) -> Vec<At> {
    at_all(root, of_kinds(root, root.table.breadth_first(root.index), kinds))
}
fn at_all(root: &At, indices: Vec<u32>) -> Vec<At> {
    indices.into_iter().map(|index| root.to(index)).collect()
}
fn of_kinds(root: &At, mut indices: Vec<u32>, kinds: &[u32]) -> Vec<u32> {
    indices.retain(|index| kinds.contains(&root.table.kind(*index)));
    indices
}
/// `getText()`.
pub fn text_of(node: &At) -> &str {
    node.table.node_text(node.index)
}

/// `name.text` of an identifier or a string literal property name.
pub fn key_name(name: &At) -> Option<String> {
    if name.is(k::IDENTIFIER) || name.is(k::STRING_LITERAL) {
        name.text()
    } else {
        None
    }
}

/// `expression.name.text` of a property access: an identifier's or a private name's text.
pub fn member_name(access: &At) -> Option<String> {
    if !access.is(k::PROPERTY_ACCESS_EXPRESSION) {
        return None;
    }
    access.child("name").and_then(|name| name.text())
}

/// `withoutParentheses`.
pub fn without_parentheses(node: &At) -> At {
    let mut current = node.clone();
    while current.is(k::PARENTHESIZED_EXPRESSION) {
        let Some(inner) = current.child("expression") else {
            break;
        };
        current = inner;
    }
    current
}

/// `calleeName`: the identifier called, or the property a property access calls.
pub fn callee_name(call: &At) -> Option<String> {
    let callee = call.child("expression")?;
    if callee.is(k::IDENTIFIER) {
        return callee.text();
    }
    member_name(&callee)
}

/// An arrow function or a function expression.
pub fn is_callback(node: &At) -> bool {
    node.is(k::ARROW_FUNCTION) || node.is(k::FUNCTION_EXPRESSION)
}
