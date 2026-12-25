use super::{BROKEN, Children, ERROR, EXTRA, Entry, FIELDS, Language, MISSING, NAMED, Nodes};
use std::num::NonZeroU16;

/// A row and a column in bytes, both from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point {
    pub row: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Range {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_point: Point,
    pub end_point: Point,
}

#[derive(Clone, Copy)]
pub struct Node<'t> {
    tree: &'t Nodes,
    at: u32,
}

impl PartialEq for Node<'_> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at && std::ptr::eq(self.tree, other.tree)
    }
}

impl Eq for Node<'_> {}

impl std::hash::Hash for Node<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id().hash(state);
    }
}

impl std::fmt::Debug for Node<'_> {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (start, end) = (self.start_position(), self.end_position());
        write!(
            out,
            "{{Node {} ({}, {}) - ({}, {})}}",
            self.kind(),
            start.row,
            start.column,
            end.row,
            end.column
        )
    }
}

impl<'t> Node<'t> {
    #[inline]
    pub(super) fn new(tree: &'t Nodes, at: u32) -> Node<'t> {
        Node { tree, at }
    }

    #[inline]
    fn entry(&self) -> &'t Entry {
        &self.tree.entries[self.at as usize]
    }

    #[inline]
    fn has(&self, flag: u8) -> bool {
        self.entry().flags & flag != 0
    }

    #[inline]
    fn to(&self, at: u32) -> Node<'t> {
        Node { tree: self.tree, at }
    }

    pub fn root(&self) -> Node<'t> {
        self.to(0)
    }

    pub fn shares_tree(&self, other: &Node) -> bool {
        std::ptr::eq(self.tree, other.tree)
    }

    /// Different for every node of every live tree.
    #[inline]
    pub fn id(&self) -> usize {
        std::ptr::from_ref(self.entry()) as usize
    }

    #[inline]
    pub fn kind_id(&self) -> u16 {
        self.entry().kind
    }

    #[inline]
    pub fn kind(&self) -> &'static str {
        self.tree.grammar.kind(self.entry().kind)
    }

    pub(super) fn grammar_language(&self) -> &'static Language {
        &self.tree.grammar.language
    }

    #[inline]
    pub fn is_named(&self) -> bool {
        self.has(NAMED)
    }

    #[inline]
    pub fn is_extra(&self) -> bool {
        self.has(EXTRA)
    }

    pub fn is_missing(&self) -> bool {
        self.has(MISSING)
    }

    pub fn is_error(&self) -> bool {
        self.entry().kind == ERROR
    }

    /// Whether the node or one below it could not be read.
    pub fn has_error(&self) -> bool {
        self.has(BROKEN)
    }

    #[inline]
    pub fn start_byte(&self) -> usize {
        self.entry().start as usize
    }

    #[inline]
    pub fn end_byte(&self) -> usize {
        self.entry().end as usize
    }

    #[inline]
    pub fn byte_range(&self) -> std::ops::Range<usize> {
        self.start_byte()..self.end_byte()
    }

    fn point(&self, row: u32, byte: u32) -> Point {
        Point {
            row: row as usize,
            column: (byte - self.tree.rows[row as usize]) as usize,
        }
    }

    #[inline]
    pub fn start_position(&self) -> Point {
        self.point(self.entry().start_row, self.entry().start)
    }

    #[inline]
    pub fn end_position(&self) -> Point {
        self.point(self.entry().end_row, self.entry().end)
    }

    pub fn range(&self) -> Range {
        let (start_point, end_point) = (self.start_position(), self.end_position());
        Range {
            start_byte: self.start_byte(),
            end_byte: self.end_byte(),
            start_point,
            end_point,
        }
    }

    pub fn utf8_text<'a>(&self, source: &'a [u8]) -> Result<&'a str, std::str::Utf8Error> {
        std::str::from_utf8(&source[self.byte_range()])
    }

    #[inline]
    pub fn parent(&self) -> Option<Node<'t>> {
        (self.at != 0).then(|| self.to(self.entry().parent))
    }

    #[inline]
    pub(super) fn first_child(&self) -> Option<Node<'t>> {
        let next = self.at + 1;
        (next < self.entry().after).then(|| self.to(next))
    }

    #[inline]
    pub(super) fn each(&self) -> Children<'t> {
        Children(self.first_child())
    }

    pub fn child_count(&self) -> u32 {
        self.each().count() as u32
    }

    pub fn named_child_count(&self) -> usize {
        self.each().filter(Node::is_named).count()
    }

    pub fn child(&self, index: u32) -> Option<Node<'t>> {
        self.each().nth(index as usize)
    }

    pub fn named_child(&self, index: u32) -> Option<Node<'t>> {
        self.each().filter(Node::is_named).nth(index as usize)
    }

    #[inline]
    pub fn next_sibling(&self) -> Option<Node<'t>> {
        let above = self.parent()?;
        let next = self.entry().after;
        (next < above.entry().after).then(|| self.to(next))
    }

    pub fn next_named_sibling(&self) -> Option<Node<'t>> {
        Children(self.next_sibling()).find(Node::is_named)
    }

    /// The node before this one in the list is its parent or the last node below its previous sibling.
    pub fn prev_sibling(&self) -> Option<Node<'t>> {
        let above = self.parent()?.at;
        let mut before = self.to(self.at - 1);
        if before.at == above {
            return None;
        }
        while before.entry().parent != above {
            before = self.to(before.entry().parent);
        }
        Some(before)
    }

    pub fn prev_named_sibling(&self) -> Option<Node<'t>> {
        std::iter::successors(self.prev_sibling(), Node::prev_sibling).find(Node::is_named)
    }

    pub(super) fn own_field(&self) -> Option<NonZeroU16> {
        NonZeroU16::new(self.entry().field.into())
    }

    pub(super) fn field_name(&self) -> Option<&'static str> {
        let field = self.entry().field;
        (field != 0).then(|| self.tree.grammar.field(field))
    }

    fn in_field(&self, wanted: impl Fn(u8) -> bool) -> Option<Node<'t>> {
        let any = self.has(FIELDS).then(|| self.each());
        any?.find(|child| child.entry().field != 0 && wanted(child.entry().field))
    }

    #[inline]
    pub fn child_by_field_name(&self, name: &str) -> Option<Node<'t>> {
        self.in_field(|field| self.tree.grammar.field(field) == name)
    }

    pub fn field_name_for_child(&self, index: u32) -> Option<&'static str> {
        self.child(index)?.field_name()
    }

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
        let holds = |child: &Node| {
            let (from, to) = (child.start_byte(), child.end_byte());
            to >= end && (to > start || (from == to && to == start))
        };
        let mut lowest = *self;
        let mut current = *self;
        while let Some(child) = current.each().find(holds).filter(|child| child.start_byte() <= start) {
            current = child;
            if counts(&child) {
                lowest = child;
            }
        }
        Some(lowest)
    }

    /// The named nodes as nested lists, for debug output.
    pub fn to_sexp(&self) -> String {
        let missing = if self.is_missing() { "MISSING " } else { "" };
        let mut out = format!("({missing}{}", self.kind());
        for child in self.each().filter(|child| child.is_named() || child.is_missing()) {
            let field = self.tree.grammar.field(child.entry().field);
            let label = if field.is_empty() {
                String::new()
            } else {
                format!("{field}: ")
            };
            out.push_str(&format!(" {label}{}", child.to_sexp()));
        }
        out.push(')');
        out
    }
}
