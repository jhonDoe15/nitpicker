//! Small questions about ESTree view nodes that many rules ask: names, wrappers and parenthesized types.
use super::view::Node;

pub const ASSERTIONS: &[&str] = &["TSAsExpression", "TSSatisfiesExpression", "TSTypeAssertion", "TSNonNullExpression"];
pub const ASSERTION_FORMS: &[&str] = &["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];
/// The wrappers that keep an expression's value: type assertions, `!` and optional chains.
pub const TYPE_WRAPPERS: &[&str] =
    &["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression", "TSTypeAssertion", "ChainExpression"];
/// The wrappers that keep an expression's value apart from its nullness.
pub const NULLISH_WRAPPERS: &[&str] = &["ChainExpression", "TSNonNullExpression", "TSAsExpression"];

/// The expression inside a wrapper of one of these kinds, which holds it as `expression`.
pub fn wrapped<'v>(node: Node<'v>, kinds: &[&str]) -> Option<Node<'v>> {
    kinds.contains(&node.kind()).then(|| node.node("expression")).flatten()
}

/// The expression inside any number of wrappers of these kinds.
pub fn unwrap<'v>(mut node: Node<'v>, kinds: &[&str]) -> Node<'v> {
    while let Some(inner) = wrapped(node, kinds) {
        node = inner;
    }
    node
}

/// The outermost wrapper of these kinds around the node, or the node.
pub fn outermost<'v>(mut node: Node<'v>, kinds: &[&str]) -> Node<'v> {
    while let Some(wrapper) = node.parent().filter(|parent| wrapped(*parent, kinds) == Some(node)) {
        node = wrapper;
    }
    node
}

/// The type inside any number of parentheses.
pub fn unparenthesized_type(mut node: Node) -> Node {
    while let Some(inner) = node.node("typeAnnotation").filter(|_| node.is("TSParenthesizedType")) {
        node = inner;
    }
    node
}

/// Whether the text of the inner node lies in the text of the outer one.
pub fn holds(outer: Node, inner: Node) -> bool {
    outer.start() <= inner.start() && inner.end() <= outer.end()
}

/// Whether the node is an identifier of that name.
pub fn is_identifier(node: Option<Node>, name: &str) -> bool {
    node.is_some_and(|node| node.is("Identifier") && node.name().as_deref() == Some(name))
}

/// Whether the node is an identifier of one of these names.
pub fn is_identifier_in(node: Option<Node>, names: &[&str]) -> bool {
    node.is_some_and(|node| {
        node.is("Identifier") && node.name().is_some_and(|name| names.contains(&name.as_ref()))
    })
}
