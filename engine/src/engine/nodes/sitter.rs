//! Navigation questions about tree-sitter nodes that rules of every grammar ask.
use crate::engine::source::{SourceFile, parent};
use std::hash::{Hash, Hasher};
use tree_sitter::Node;

/// The children one after another, for a caller that needs no list of them.
pub fn each_child(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    node.children(&mut node.walk())
}

/// The children of the node that stand in the field.
pub fn fields<'t>(node: Node<'t>, name: &str) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.children_by_field_name(name, &mut cursor).collect()
}

/// The named children that are code: comments left out.
pub fn code_children(node: Node) -> Vec<Node> {
    each_child(node)
        .filter(Node::is_named)
        .filter(|part| !part.kind().ends_with("comment"))
        .collect()
}

/// The parent, its parent and so on up to the root.
pub fn ancestors(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    std::iter::successors(parent(node), |above| parent(*above))
}

/// The nearest ancestor of one of `kinds`, unless an ancestor of one of `stops` comes first.
pub fn ancestor_until<'t>(node: Node<'t>, kinds: &[&str], stops: &[&str]) -> Option<Node<'t>> {
    let mut current = parent(node);
    while let Some(above) = current {
        if kinds.contains(&above.kind()) {
            return Some(above);
        }
        if stops.contains(&above.kind()) {
            return None;
        }
        current = parent(above);
    }
    None
}

/// The farthest ancestor that passes `test`.
pub fn outermost_ancestor<'t>(node: Node<'t>, test: impl Fn(Node<'t>) -> bool) -> Option<Node<'t>> {
    ancestors(node).filter(|above| test(*above)).last()
}

/// The highest ancestor of `node` below the root of kind `root`, or the node itself when its parent is the root.
pub fn below_root<'t>(node: Node<'t>, root: &str) -> Node<'t> {
    super::highest(node, |at| parent(*at), |above, _| above.kind() != root)
}

/// What a leaf is to the duplicate pass: its kind and, when it is named, its text.
pub fn token_kind(file: &SourceFile, node: Node) -> u32 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    node.kind_id().hash(&mut hasher);
    if node.is_named() {
        file.text_of(node).hash(&mut hasher);
    }
    hasher.finish() as u32
}
