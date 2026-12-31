//! Ways through a tree that the rules over functions share.
use super::tree::{Tree, pre_order};

/// The node and all below it, each before what it holds.
pub fn nodes(tree: &Tree) -> Vec<&Tree> {
    let mut found = Vec::new();
    pre_order(tree, &mut found);
    found
}

/// The statement of a block that has no other.
pub fn only_statement(block: &Tree) -> Option<&Tree> {
    let statements = &block.children;
    statements
        .first()
        .filter(|_| block.is("block") && statements.len() == 1)
}
