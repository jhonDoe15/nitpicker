//! Following a variable to the value it was given. Code can give a variable a value that reads that same variable,
//! and use one variable many times on the way to another: the first must end and the second must not be worked out
//! again. Every walk from a name to its initializer goes through here.
use super::static_value::Js;
use super::static_value::calls::{mark_unsure, take_unsure};
use oxc_semantic::SymbolId;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

pub struct Followed<Key, Answer> {
    on_the_way: RefCell<HashSet<SymbolId>>,
    known: RefCell<HashMap<Key, Answer>>,
}

impl<Key, Answer> Default for Followed<Key, Answer> {
    fn default() -> Self {
        Followed {
            on_the_way: RefCell::default(),
            known: RefCell::default(),
        }
    }
}

impl<Key: Eq + Hash, Answer: Clone> Followed<Key, Answer> {
    /// The answer for `key`, worked out by `work` the first time; `None` when `symbol` is met on its own way.
    pub fn once(&self, symbol: SymbolId, key: Key, work: impl FnOnce() -> Answer) -> Option<Answer> {
        if let Some(known) = self.known.borrow().get(&key) {
            return Some(known.clone());
        }
        if !self.on_the_way.borrow_mut().insert(symbol) {
            return None;
        }
        let answer = work();
        self.on_the_way.borrow_mut().remove(&symbol);
        self.known.borrow_mut().insert(key, answer.clone());
        Some(answer)
    }
}

/// A static value and whether working it out was marked unsure, which a kept answer marks again.
pub type Evaluated = (Option<Js>, bool);

impl<Key: Eq + Hash> Followed<Key, Evaluated> {
    pub fn value(&self, symbol: SymbolId, key: Key, work: impl FnOnce() -> Option<Js>) -> Option<Js> {
        let before = take_unsure();
        let answer = self.once(symbol, key, || (work(), take_unsure()));
        let (found, unsure) = answer.unwrap_or((None, true));
        if before || unsure {
            mark_unsure();
        }
        found
    }
}
