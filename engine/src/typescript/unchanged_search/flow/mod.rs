//! What values may be parts of, what code writes to, and where the parts that a search visits come from.
pub mod effects;
mod fields;
mod parts;
pub mod trace;
pub mod values;

use super::code::{FunctionId, Id, Symbol};
use super::world::World;
use effects::Effects;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::Hash;
use trace::Trail;
use values::Value;

/// How deep one question may lead to others before the answer is the one that says least.
const MAX_DEPTH: usize = 300;

/// An answer that only ever gets more, so that asking again comes to an end.
pub trait Grows {
    fn grow(&mut self, other: Self);
}

impl<T: Ord> Grows for BTreeSet<T> {
    fn grow(&mut self, other: Self) {
        self.extend(other);
    }
}

/// Answers that may depend on each other. They start out empty and grow until nothing changes.
pub struct Table<K, V> {
    known: RefCell<HashMap<K, V>>,
    asked: RefCell<HashSet<K>>,
    done: RefCell<HashSet<K>>,
}

impl<K, V> Default for Table<K, V> {
    fn default() -> Self {
        Table {
            known: RefCell::default(),
            asked: RefCell::default(),
            done: RefCell::default(),
        }
    }
}

impl<K: Clone + Eq + Hash, V: Clone + Default + PartialEq + Grows> Table<K, V> {
    fn answer(&self, flow: &Flow, key: K, work: impl FnOnce() -> V) -> V {
        let known = || self.known.borrow().get(&key).cloned().unwrap_or_default();
        if self.done.borrow().contains(&key) || !self.asked.borrow_mut().insert(key.clone()) {
            return known();
        }
        let before = known();
        let mut found = work();
        found.grow(before.clone());
        if found != before {
            flow.changed.set(true);
            self.known.borrow_mut().insert(key, found.clone());
        }
        found
    }

    fn next_round(&self) {
        self.asked.borrow_mut().clear();
    }

    fn finish(&self) {
        self.done.borrow_mut().extend(self.asked.borrow_mut().drain());
    }
}

pub struct Flow {
    pub world: World,
    values: Table<(usize, Symbol), Value>,
    answers: Table<(usize, FunctionId), Value>,
    effects: Table<(usize, FunctionId), Effects>,
    trails: Table<(usize, Symbol), BTreeSet<Trail>>,
    given_back: Table<(usize, FunctionId), BTreeSet<Trail>>,
    changed: Cell<bool>,
    solving: Cell<bool>,
    depth: Cell<usize>,
}

impl Flow {
    pub fn new(world: World) -> Flow {
        Flow {
            world,
            values: Table::default(),
            answers: Table::default(),
            effects: Table::default(),
            trails: Table::default(),
            given_back: Table::default(),
            changed: Cell::new(false),
            solving: Cell::new(false),
            depth: Cell::new(0),
        }
    }

    /// Asks again until the answers that depend on each other no longer change.
    pub fn solved<T>(&self, ask: impl Fn() -> T) -> T {
        if self.solving.replace(true) {
            return ask();
        }
        let answer = loop {
            self.changed.set(false);
            let answer = ask();
            if !self.changed.get() || self.world.is_spent() {
                break answer;
            }
            self.values.next_round();
            self.answers.next_round();
            self.effects.next_round();
            self.trails.next_round();
            self.given_back.next_round();
        };
        self.values.finish();
        self.answers.finish();
        self.effects.finish();
        self.trails.finish();
        self.given_back.finish();
        self.solving.set(false);
        answer
    }

    fn deeper<T>(&self, otherwise: T, work: impl FnOnce() -> T) -> T {
        if self.depth.get() >= MAX_DEPTH || !self.world.step() {
            return otherwise;
        }
        self.depth.set(self.depth.get() + 1);
        let found = work();
        self.depth.set(self.depth.get() - 1);
        found
    }

    /// The function that an argument stands for: written there, or named.
    pub fn callback(&self, module: usize, id: Id) -> Option<(usize, FunctionId)> {
        match self.world.meaning(module, id) {
            super::world::Meaning::Function(home, function) => Some((home, function)),
            _ => None,
        }
    }
}
