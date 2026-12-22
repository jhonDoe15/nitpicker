//! Walks that every syntax tree of the engine shares, whatever its node type: tree-sitter nodes, the ESTree view of
//! TypeScript, the compiler's tables.
pub mod java_kinds;
pub mod sitter;

/// The node and everything under it, parents before children, the children of a node in the order `children` gives.
pub fn preorder<T: Clone>(root: T, children: impl Fn(&T) -> Vec<T>) -> Vec<T> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        pending.extend(children(&node).into_iter().rev());
        found.push(node);
    }
    found
}

/// The node and everything under it, level by level: the node, its children, their children, and so on.
pub fn breadth_first<T: Clone>(root: T, children: impl Fn(&T) -> Vec<T>) -> Vec<T> {
    let mut found = vec![root];
    let mut next = 0;
    while next < found.len() {
        let below = children(&found[next]);
        found.extend(below);
        next += 1;
    }
    found
}

/// The highest node reached from `node` by climbing to the parent while `keep(parent, child)` holds.
pub fn highest<T: Clone>(
    node: T,
    parent: impl Fn(&T) -> Option<T>,
    keep: impl Fn(&T, &T) -> bool,
) -> T {
    let mut current = node;
    while let Some(above) = parent(&current).filter(|above| keep(above, &current)) {
        current = above;
    }
    current
}
