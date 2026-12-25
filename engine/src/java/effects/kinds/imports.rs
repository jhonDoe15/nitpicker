//! What the analysis of a module leaves for the modules that depend on it: the summaries of the methods of its own
//! classes, worked out in its own view (its class path, its implementations, its listeners). A module that has
//! such a class among its in-build dependencies reads the summary here and does not go over the class's call
//! sites again, so each class of a build is summarised once, by the module that compiled it.
use super::summaries::Sum;
use std::collections::HashMap;
use std::rc::Rc;

/// The summaries of one kind, by method key: each kind of I/O with the call path to it.
pub type Table = HashMap<String, Vec<(String, Vec<String>)>>;

/// Which summaries: the kinds of I/O, the writes a retry repeats, or the rows and messages of a dual write.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Which {
    Kinds,
    Writes,
    Events,
    Starts,
}

#[derive(Debug, Default)]
pub struct Exported {
    tables: [Table; 4],
}

impl Exported {
    pub fn set(&mut self, which: Which, table: Table) {
        self.tables[which as usize] = table;
    }

    /// The summary of a method of the module, empty when it reaches nothing.
    pub fn sum(&self, which: Which, key: &str) -> Sum {
        let rows = self.tables[which as usize].get(key).map_or(&[][..], Vec::as_slice);
        Sum(rows
            .iter()
            .map(|(kind, path)| (kind.clone(), Rc::new(path.clone())))
            .collect())
    }
}
