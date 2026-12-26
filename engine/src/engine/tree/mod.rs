//! The syntax tree every check of a tree-sitter language reads: one list of nodes, parents before children, made
//! once after parsing. The parser's own tree is dropped, because moving through it costs a search per step.
//!
//! The types have the names and methods of the `tree-sitter` crate, and the crate root offers them as `tree_sitter`,
//! so `use tree_sitter::Node` in a check means the `Node` of this module.
//!
//! Known bug of the library, not copied: its sibling methods pass over an empty node, such as the `;` the grammar
//! adds where one is missing, although it is among the children. Here it is a sibling like any other.
mod build;
mod cursor;
mod grammar;
mod node;
#[cfg(test)]
mod tests;

pub use cursor::{Children, TreeCursor};
pub use node::Node;
pub use tree_sitter_library::Language;

use grammar::Grammar;
use std::sync::Arc;

/// One node: the bytes and rows it spans, and where the nodes around it stand in the list.
struct Entry {
    start: u32,
    end: u32,
    start_row: u32,
    end_row: u32,
    parent: u32,
    /// The place after the last node below this one, which is that of its next sibling when it has one.
    after: u32,
    kind: u16,
    field: u8,
    flags: u8,
}

const NAMED: u8 = 1;
const EXTRA: u8 = 2;
const MISSING: u8 = 4;
const BROKEN: u8 = 8;
/// Some child stands in a field that `child_by_field_name` finds. In an `ERROR` node it finds none, as in the parser
/// library, which has no list of the fields of such a node.
const FIELDS: u8 = 16;

/// The kind of a node that holds what the grammar could not read.
const ERROR: u16 = u16::MAX;

struct Nodes {
    entries: Vec<Entry>,
    /// The byte at which each row starts.
    rows: Vec<u32>,
    /// How many levels the deepest node lies below the root.
    depth: usize,
    grammar: &'static Grammar,
}

/// A parsed file. Clones share the nodes, which stay in place while any clone lives.
#[derive(Clone)]
pub struct Tree(Arc<Nodes>);

impl Tree {
    pub fn root_node(&self) -> Node<'_> {
        Node::new(&self.0, 0)
    }

    pub fn walk(&self) -> TreeCursor<'_> {
        self.root_node().walk()
    }

    /// The memory the nodes take.
    pub fn bytes(&self) -> usize {
        std::mem::size_of_val(self.0.entries.as_slice()) + std::mem::size_of_val(self.0.rows.as_slice())
    }

    /// How many levels the deepest node lies below the root.
    pub fn depth(&self) -> usize {
        self.0.depth
    }

    /// Whether both are the tree of one parse.
    pub fn shares_nodes(&self, other: &Tree) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The tree-sitter parser of one grammar, giving flat trees.
pub struct Parser {
    inner: tree_sitter_library::Parser,
    grammar: Option<&'static Grammar>,
}

impl Parser {
    pub fn new() -> Parser {
        Parser {
            inner: tree_sitter_library::Parser::new(),
            grammar: None,
        }
    }

    pub fn set_language(&mut self, language: &Language) -> Result<(), tree_sitter_library::LanguageError> {
        self.inner.set_language(language)?;
        self.grammar = Some(Grammar::of(language));
        Ok(())
    }

    /// `old` is there for the shape of the `tree-sitter` call; a flat tree cannot be parsed again in part.
    pub fn parse(&mut self, text: impl AsRef<[u8]>, _old: Option<&Tree>) -> Option<Tree> {
        let grammar = self.grammar?;
        let parsed = self.inner.parse(text.as_ref(), None)?;
        Some(Tree(Arc::new(build::flat(&parsed, text.as_ref(), grammar))))
    }
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}
