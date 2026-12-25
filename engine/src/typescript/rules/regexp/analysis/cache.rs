//! What the analysis knows of one pattern, kept for every rule that reads it: the `CacheInstance` of
//! regexp-ast-analysis. The first consumed characters are kept per element and direction across all rules, as the
//! plugin keeps them, which matters where two word boundaries ask after each other.
use super::Flags;
use super::chars::env::{self, Env};
use super::chars::unicode_set::UnicodeSet;
use super::chars::{CharSet, element};
use super::first::FirstConsumed;
use crate::typescript::rules::regexp::ast::{Id, Pattern};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub struct Analysis<'p> {
    pub pattern: &'p Pattern,
    pub flags: Flags,
    pub env: &'static Env,
    sets: RefCell<HashMap<Id, Rc<UnicodeSet>>>,
    pub(super) first: RefCell<HashMap<(Id, bool), Rc<FirstConsumed>>>,
    /// Set where the plugin would throw: refa refuses a property, or a property of strings is read.
    pub refused: Cell<bool>,
}

impl<'p> Analysis<'p> {
    pub fn new(pattern: &'p Pattern, flags: Flags) -> Analysis<'p> {
        let env = env::of(flags.unicode || flags.unicode_sets, flags.ignore_case);
        Analysis {
            pattern,
            flags,
            env,
            sets: RefCell::default(),
            first: RefCell::default(),
            refused: Cell::new(false),
        }
    }

    /// `toUnicodeSet` of a character element; the empty set, with the pattern refused, where refa throws.
    pub fn set(&self, id: Id) -> Rc<UnicodeSet> {
        if let Some(known) = self.sets.borrow().get(&id) {
            return known.clone();
        }
        let set = element::unicode_set(self.pattern, id, self.flags).unwrap_or_else(|| {
            self.refused.set(true);
            UnicodeSet::of_chars(self.env.empty.clone())
        });
        let set = Rc::new(set);
        self.sets.borrow_mut().insert(id, set.clone());
        set
    }

    /// `toUnicodeSet` of several elements, unioned.
    pub fn set_of(&self, ids: &[Id]) -> UnicodeSet {
        let sets: Vec<Rc<UnicodeSet>> = ids.iter().map(|id| self.set(*id)).collect();
        let max = sets.iter().fold(self.env.max, |max, set| max.max(set.chars.max));
        let chars = CharSet::union_of(max, sets.iter().map(|set| &set.chars));
        let words = sets.iter().flat_map(|set| set.words.iter().cloned()).collect();
        UnicodeSet {
            chars,
            words,
            folding: sets.iter().find_map(|set| set.folding),
        }
    }

    /// `JS.createCharSet` of ranges.
    pub fn created(&self, ranges: Vec<(u32, u32)>) -> CharSet {
        element::created(ranges, self.flags)
    }

    /// `toCharSet`.
    pub fn chars(&self, id: Id) -> CharSet {
        self.set(id).chars.clone()
    }

    pub fn empty(&self) -> CharSet {
        self.env.empty.clone()
    }
}
