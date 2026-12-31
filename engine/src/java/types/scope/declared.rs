//! Where a file declares a class, found by name without walking its tree.
use super::FileScope;
use tree_sitter::Node;

impl FileScope {
    /// The node under `root`, the tree this scope was read from, that declares the class `name`.
    pub fn declaration_of<'t>(&self, root: Node<'t>, name: &str) -> Option<Node<'t>> {
        let (start, end) = *self.spans.get(name)?;
        let mut node = root.descendant_for_byte_range(start, end)?;
        while self.names.get(&node.id()).is_none_or(|known| known != name) {
            node = node.parent()?;
        }
        Some(node)
    }
}
