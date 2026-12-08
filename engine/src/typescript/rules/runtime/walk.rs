//! The node-views helpers of the ESLint plugin that the runtime rules share.
use crate::typescript::rules::support::view::Node;

/// `nameOf`: the `name` of a node that has one as a string.
pub fn name_of(node: Option<Node>) -> Option<String> {
    node?.name().map(|name| name.into_owned())
}

/// `nodesWithoutNested`: the nodes under `root` (itself included), parents first in `nodeChildren` order, without
/// descending into a node of the `nested` kinds other than `root`.
pub fn without_nested<'v>(root: Node<'v>, nested: &[&str]) -> Vec<Node<'v>> {
    walk(root, |node| node != root && nested.contains(&node.kind()))
}

/// `depthFirst` with `nodeChildren`, skipping the children of every node for which `stop` holds.
pub fn walk<'v>(root: Node<'v>, stop: impl Fn(Node<'v>) -> bool) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        found.push(node);
        if !stop(node) {
            pending.extend(node.children().into_iter().rev());
        }
    }
    found
}
