use tree_sitter::Node;

pub trait Fields<'t> {
    /// The child in a named field of a Java node.
    fn field(&self, name: &'static str) -> Option<Node<'t>>;
}

impl<'t> Fields<'t> for Node<'t> {
    #[inline]
    fn field(&self, name: &'static str) -> Option<Node<'t>> {
        self.child_by_field_name(name)
    }
}
