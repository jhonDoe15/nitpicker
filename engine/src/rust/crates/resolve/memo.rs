//! What a lookup keeps so that modules which glob-import each other are searched once and not once per path to
//! them. An answer is kept for good when no cycle and no depth limit cut anything below it. One that a cut shaped
//! is kept only until the outermost lookup ends, or until a module above it finds the name after all, so that the
//! answers stay those of a search that keeps nothing.
use super::{DEPTH, Lookup};
use std::collections::HashMap;

pub(super) type Key = (String, String);

/// The answers no cut shaped, each with how many levels below its start the search went.
#[derive(Default)]
pub(super) struct Lasting {
    clean: HashMap<Key, (Lookup, usize)>,
    /// The answers of outermost lookups that met a cycle: right for another outermost lookup only.
    outermost: HashMap<(Key, usize), Lookup>,
}

/// The lookups under way and what they have met.
#[derive(Default)]
pub(super) struct Trail {
    visiting: std::collections::HashSet<Key>,
    provisional: HashMap<Key, (usize, Lookup)>,
    order: Vec<Key>,
    cut: bool,
    deepest: usize,
}

/// What `Trail::enter` saw before the lookup it opens.
pub(super) struct Mark {
    cut: bool,
    deepest: usize,
    order: usize,
}

impl Trail {
    /// The answer to give at once for `key`, if there is one.
    pub(super) fn known(&mut self, lasting: &Lasting, key: &Key, depth: usize) -> Option<Lookup> {
        if depth > DEPTH || self.visiting.contains(key) {
            self.cut = true;
            return Some(Lookup::Unknown);
        }
        if let Some((found, below)) = lasting.clean.get(key)
            && depth + below <= DEPTH
        {
            self.deepest = self.deepest.max(depth + below);
            return Some(found.clone());
        }
        let outermost = lasting
            .outermost
            .get(&(key.clone(), depth))
            .filter(|_| self.visiting.is_empty());
        if let Some(found) = outermost {
            self.cut = true;
            return Some(found.clone());
        }
        let (at, found) = self.provisional.get(key)?;
        (depth >= *at).then(|| {
            self.cut = true;
            found.clone()
        })
    }

    pub(super) fn enter(&mut self, key: &Key, depth: usize) -> Mark {
        let mark = Mark {
            cut: self.cut,
            deepest: self.deepest,
            order: self.order.len(),
        };
        self.visiting.insert(key.clone());
        self.cut = false;
        self.deepest = depth;
        mark
    }

    pub(super) fn leave(&mut self, lasting: &mut Lasting, key: Key, depth: usize, mark: &Mark, found: &Lookup) {
        self.visiting.remove(&key);
        let below = self.deepest - depth;
        if !self.cut {
            lasting.clean.insert(key, (found.clone(), below));
        } else if self.visiting.is_empty() {
            lasting.outermost.insert((key, depth), found.clone());
        } else if matches!(found, Lookup::Found(_)) {
            for stale in self.order.drain(mark.order..) {
                self.provisional.remove(&stale);
            }
        } else {
            self.order.push(key.clone());
            self.provisional.insert(key, (depth, found.clone()));
        }
        if self.visiting.is_empty() {
            self.order.clear();
            self.provisional.clear();
        }
        self.cut |= mark.cut;
        self.deepest = self.deepest.max(mark.deepest);
    }
}
