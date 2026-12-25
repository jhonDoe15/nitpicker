//! What runs between two turns of a loop, because the list that it goes through is made while it is read.
use super::Judge;
use super::loops::Turn;
use crate::typescript::unchanged_search::code::types::Type;
use crate::typescript::unchanged_search::code::{Id, Kind};
use crate::typescript::unchanged_search::flow::Grows;
use crate::typescript::unchanged_search::flow::effects::Effects;
use crate::typescript::unchanged_search::world::calls::Called;
use std::collections::HashSet;

/// Types of values that run code of their own for each element.
const LAZY: [&str; 5] = [
    "Generator",
    "Iterator",
    "AsyncGenerator",
    "AsyncIterator",
    "AsyncIterable",
];

impl Judge<'_> {
    /// What the generators do that the list of a loop comes from, or nothing when that cannot be told.
    pub fn between_turns(&self, turn: &Turn) -> Option<Effects> {
        let mut found = Effects::default();
        let mut left: Vec<Id> = turn.list.into_iter().collect();
        let mut seen = HashSet::new();
        if turn.list.is_some_and(|list| self.is_lazy(list)) {
            return None;
        }
        while let Some(list) = left.pop() {
            for id in self.code.run_in(list) {
                match self.code.kind(id) {
                    Kind::Name(symbol) if seen.insert(*symbol) => {
                        let sources = self.code.symbols[*symbol].sources.iter();
                        left.extend(sources.filter_map(super::super::code::Source::value));
                    }
                    Kind::Call { .. } if self.gives_elements_later(id) => {
                        let mut done = self.flow.effects(0, id);
                        done.yields = false;
                        if !done.is_known() {
                            return None;
                        }
                        found.grow(done);
                    }
                    _ => {}
                }
            }
        }
        Some(found)
    }

    fn gives_elements_later(&self, call: Id) -> bool {
        match self.world().called(0, call) {
            Called::Project { module, function, .. } => self.world().module(module).function(function).yields,
            _ => false,
        }
    }

    /// The type says that code runs for each element, and a call that could be read is not what gives it.
    fn is_lazy(&self, list: Id) -> bool {
        match self.world().type_of(0, list).written {
            Type::Instance(_) => true,
            Type::Named(name, _) => LAZY.contains(&name.as_str()),
            _ => false,
        }
    }
}
