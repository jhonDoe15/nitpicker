//! A parsed file that several checks look at. What they need of its tree is worked out for the first one that asks.
//! The cells stand apart from `ParsedFile`, whose lifetime could not be shortened with them inside.
use super::support::nodes::Nodes;
use super::tree::Tree;
use super::{ParsedFile, structure};
use crate::near::units::Unit;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::Arc;

pub struct SharedFile<'a> {
    file: ParsedFile<'a>,
    nodes: OnceCell<Nodes<'a>>,
    tree: OnceCell<Tree<'a>>,
    units: OnceCell<Vec<Arc<Unit>>>,
}

impl<'a> From<ParsedFile<'a>> for SharedFile<'a> {
    fn from(file: ParsedFile<'a>) -> SharedFile<'a> {
        SharedFile {
            file,
            nodes: OnceCell::new(),
            tree: OnceCell::new(),
            units: OnceCell::new(),
        }
    }
}

impl<'a> Deref for SharedFile<'a> {
    type Target = ParsedFile<'a>;

    fn deref(&self) -> &ParsedFile<'a> {
        &self.file
    }
}

impl<'a> SharedFile<'a> {
    /// The nodes with their scopes, symbols and references.
    pub fn nodes(&self) -> &Nodes<'a> {
        self.nodes.get_or_init(|| Nodes::of(self.file.program))
    }

    /// The nodes in the order they are written.
    pub fn tree(&self) -> &Tree<'a> {
        self.tree.get_or_init(|| Tree::of(self.file.program))
    }

    /// The functions of the file as units, as `units` reads them.
    pub fn units(&self) -> &[Arc<Unit>] {
        self.units
            .get_or_init(|| units(&self.file, self.tree()).into_iter().map(Arc::new).collect())
    }
}

/// The functions of a file as units that do not say which file they are of, and where an imported name stands for
/// itself.
pub fn units(file: &ParsedFile, tree: &Tree) -> Vec<Unit> {
    structure::reuse::units::units(file, tree, "", &HashMap::new())
}
