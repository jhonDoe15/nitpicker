//! A canonical tree by the places of its nodes, with the keys of the statements that its longer blocks hold.
use super::logic::Reading;
use crate::near::canonical::canonical_tree;
use crate::near::keys::{ABSTRACT, EXACT, key_of};
use crate::near::tree::{Tree, size_of};
use std::collections::HashMap;

pub const MIN_STATEMENTS: usize = 3;

pub struct Place {
    pub node: Tree,
    /// The place after the last node below this one.
    pub after: usize,
    /// The number of the abstract key of a statement in a block that is long enough for a run.
    pub key: u32,
}

pub struct Side {
    pub places: Vec<Place>,
    /// The blocks that are long enough for a run.
    pub blocks: Vec<usize>,
    pub size: usize,
    pub exact: String,
    pub logic: Reading,
    /// The keys of the statements, until all sides number them together.
    unnumbered: Vec<(usize, String)>,
}

impl Side {
    pub fn of(original: Tree) -> Self {
        let tree = canonical_tree(original).tree;
        let mut side = Self {
            places: Vec::new(),
            blocks: Vec::new(),
            size: size_of(&tree),
            exact: key_of(&tree, &EXACT),
            logic: Reading::of(&tree),
            unnumbered: Vec::new(),
        };
        side.add(&tree);
        side
    }

    fn add(&mut self, node: &Tree) {
        let at = self.places.len();
        self.places.push(Place {
            node: node.clone(),
            after: 0,
            key: 0,
        });
        let holds_runs = node.is("block") && node.children.len() >= MIN_STATEMENTS;
        if holds_runs {
            self.blocks.push(at);
        }
        for child in &node.children {
            if holds_runs {
                self.unnumbered.push((self.places.len(), key_of(child, &ABSTRACT)));
            }
            self.add(child);
        }
        self.places[at].after = self.places.len();
    }

    pub fn number(&mut self, numbers: &mut HashMap<String, u32>) {
        for (at, key) in std::mem::take(&mut self.unnumbered) {
            let next = u32::try_from(numbers.len()).expect("fewer keys than numbers");
            self.places[at].key = *numbers.entry(key).or_insert(next);
        }
    }

    pub fn node(&self, at: usize) -> &Tree {
        &self.places[at].node
    }

    pub fn children(&self, at: usize) -> Vec<usize> {
        let mut next = at + 1;
        let children = self.places[at].node.children.iter().map(|_| {
            let child = next;
            next = self.places[child].after;
            child
        });
        children.collect()
    }
}
