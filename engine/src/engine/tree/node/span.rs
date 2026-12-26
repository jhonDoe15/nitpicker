//! The lowest node that spans a range of bytes. The nodes of a file stand in the order of their first bytes, so the
//! last node that starts at or before the range is found by halving, and the answer is that node or one around it. That
//! keeps a question in a file of thousands of items as cheap as in a small one. A range without bytes is still searched
//! level by level.
use super::Node;

impl<'t> Node<'t> {
    /// The lowest node that spans the bytes, this one when no child does.
    pub fn descendant_for_byte_range(&self, start: usize, end: usize) -> Option<Node<'t>> {
        self.spanning(start, end, |_| true)
    }

    pub fn named_descendant_for_byte_range(&self, start: usize, end: usize) -> Option<Node<'t>> {
        self.spanning(start, end, Node::is_named)
    }

    fn spanning(&self, start: usize, end: usize, counts: impl Fn(&Node<'t>) -> bool) -> Option<Node<'t>> {
        if start > end {
            return None;
        }
        if start == end {
            return Some(self.spanning_none(start, counts));
        }
        let below = &self.tree.entries[self.at as usize + 1..self.entry().after as usize];
        let before = below.partition_point(|entry| entry.start as usize <= start);
        let mut at = self.to(self.at + u32::try_from(before).ok()?);
        while at.at > self.at && (at.end_byte() < end || !counts(&at)) {
            at = at.parent()?;
        }
        Some(at)
    }

    /// For a range without bytes, which an empty node may answer: the first child that holds it, level by level.
    fn spanning_none(&self, place: usize, counts: impl Fn(&Node<'t>) -> bool) -> Node<'t> {
        let holds = |child: &Node| child.end_byte() > place || (child.start_byte(), child.end_byte()) == (place, place);
        let (mut lowest, mut current) = (*self, *self);
        while let Some(child) = current.each().find(holds).filter(|child| child.start_byte() <= place) {
            current = child;
            if counts(&child) {
                lowest = child;
            }
        }
        lowest
    }
}
