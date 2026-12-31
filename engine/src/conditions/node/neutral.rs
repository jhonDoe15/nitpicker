//! The node as the parts of the engine read it that compare functions, and back.
use super::{Node, Tree, each};
use crate::near::tree;
use std::collections::HashSet;
use std::sync::Arc;

pub fn neutral(node: &Node) -> tree::Tree {
    Arc::new(tree::Node {
        kind: node.kind,
        children: node.children.iter().map(|child| neutral(child)).collect(),
        value: node.value.clone(),
        text: node.text.clone(),
        item: node.item.clone(),
        binding: node.binding,
        literal: node.literal,
        commutes: None,
        unstable: node.unstable,
        start: node.start,
        end: node.end,
    })
}

/// The tree of a function that has been compared with others. It takes the texts over instead of copying them, and
/// frees each node of the given tree on the way.
/// Whether an address is taken is not known afterwards; only Go trees say it.
pub fn from_neutral(tree: tree::Tree) -> Tree {
    let tree::Node {
        kind,
        children,
        value,
        text,
        item,
        binding,
        literal,
        commutes: _,
        unstable,
        start,
        end,
    } = Arc::unwrap_or_clone(tree);
    Arc::new(Node {
        kind,
        children: children.into_iter().map(from_neutral).collect(),
        value,
        text,
        item,
        literal,
        binding,
        start,
        end,
        unstable,
        ..Node::default()
    })
}

/// The names in the tree whose address is taken.
pub fn addressed_names(tree: &Tree) -> HashSet<super::Text> {
    let mut names = HashSet::new();
    each(tree, &mut |node| {
        names.extend(node.value.clone().filter(|_| node.address_taken && node.is_bound()));
    });
    names
}
