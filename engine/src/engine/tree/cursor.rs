use super::{Language, Node};

/// Walks the nodes under the one it was made for.
#[derive(Clone)]
pub struct TreeCursor<'t> {
    top: Node<'t>,
    node: Node<'t>,
}

impl<'t> TreeCursor<'t> {
    pub(super) fn new(top: Node<'t>) -> TreeCursor<'t> {
        TreeCursor { top, node: top }
    }

    #[inline]
    pub fn node(&self) -> Node<'t> {
        self.node
    }

    /// The field of the current node in its parent; the node the walk began at has none.
    pub fn field_id(&self) -> Option<std::num::NonZeroU16> {
        if self.node == self.top {
            None
        } else {
            self.node.own_field()
        }
    }

    pub fn field_name(&self) -> Option<&'static str> {
        self.field_id().and_then(|_| self.node.field_name())
    }

    #[inline]
    pub fn goto_first_child(&mut self) -> bool {
        self.go(self.node.first_child())
    }

    #[inline]
    pub fn goto_next_sibling(&mut self) -> bool {
        self.node != self.top && self.go(self.node.next_sibling())
    }

    #[inline]
    pub fn goto_parent(&mut self) -> bool {
        self.node != self.top && self.go(self.node.parent())
    }

    #[inline]
    fn go(&mut self, to: Option<Node<'t>>) -> bool {
        self.node = to.unwrap_or(self.node);
        to.is_some()
    }
}

/// The children of a node, in order.
#[derive(Clone)]
pub struct Children<'t>(pub(super) Option<Node<'t>>);

impl<'t> Iterator for Children<'t> {
    type Item = Node<'t>;

    #[inline]
    fn next(&mut self) -> Option<Node<'t>> {
        let node = self.0?;
        self.0 = node.next_sibling();
        Some(node)
    }
}

impl<'t> Node<'t> {
    #[inline]
    pub fn walk(&self) -> TreeCursor<'t> {
        TreeCursor::new(*self)
    }

    /// The cursor is there for the shape of the `tree-sitter` call and is not moved.
    #[inline]
    pub fn children(&self, _: &mut TreeCursor<'t>) -> Children<'t> {
        self.each()
    }

    #[inline]
    pub fn named_children(&self, _: &mut TreeCursor<'t>) -> impl Iterator<Item = Node<'t>> + use<'t> {
        self.each().filter(Node::is_named)
    }

    pub fn children_by_field_name(
        &self,
        name: &str,
        _: &mut TreeCursor<'t>,
    ) -> impl Iterator<Item = Node<'t>> + use<'t> {
        let field = self.language().field_id_for_name(name);
        self.each()
            .filter(move |child| field.is_some() && child.own_field() == field)
    }

    pub fn language(&self) -> &'static Language {
        self.grammar_language()
    }
}
