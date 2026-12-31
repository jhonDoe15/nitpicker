//! The node as the parts of the engine read it that compare functions.
use super::{Node, each};
use crate::near::tree;
use std::collections::HashSet;
use std::sync::Arc;

pub fn neutral(node: &Node) -> tree::Tree {
    Arc::new(tree::Node {
        kind: node.kind.into(),
        children: node.children.iter().map(|child| neutral(child)).collect(),
        value: node.value.clone(),
        text: node.text.clone(),
        item: node.item.clone(),
        binding: node.binding.map(tree::Text::from),
        literal: node.literal.map(tree::Text::from),
        commutes: None,
        start: node.start,
        end: node.end,
    })
}

/// The names in the tree whose address is taken.
pub fn addressed_names(tree: &super::Tree) -> HashSet<super::Text> {
    let mut names = HashSet::new();
    each(tree, &mut |node| {
        names.extend(node.value.clone().filter(|_| node.address_taken && node.is_bound()));
    });
    names
}
