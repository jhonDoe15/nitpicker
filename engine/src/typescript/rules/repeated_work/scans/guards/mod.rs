//! `pairings/guards/`: what the code around a pairing has checked before it runs.
pub mod facts;
pub mod flags;
pub mod lengths;
pub mod unchanged;

use crate::typescript::rules::support::view::Node;

/// `statementsOf`: the statements a block holds.
pub fn statements_of(parent: Node) -> Vec<Node> {
    match parent.kind() {
        "BlockStatement" | "Program" | "StaticBlock" | "TSModuleBlock" => parent.nodes("body"),
        "SwitchCase" => parent.nodes("consequent"),
        _ => Vec::new(),
    }
}

/// The statements before `node` in its block and in every block around it.
pub fn statements_before(node: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut at = node;
    while let Some(parent) = at.parent() {
        let siblings = statements_of(parent);
        let before = siblings.iter().position(|sibling| *sibling == at).unwrap_or(0);
        found.extend(siblings.into_iter().take(before));
        at = parent;
    }
    found
}
