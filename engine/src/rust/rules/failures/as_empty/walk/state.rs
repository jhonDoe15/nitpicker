use super::super::calls::Called;
use super::super::calls::fate::Fate;
use super::values::{OTHER, Value};
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum Event {
    Ran(Rc<Ran>),
    Read(Rc<Called>),
    Skipped { called: Rc<Called> },
    Claimed { node: u32, because: Option<u32> },
}

#[derive(Debug)]
pub struct Ran {
    pub called: Called,
    pub fate: Fate,
    pub because: Option<u32>,
    pub takes_place: bool,
    pub loses: bool,
    pub gives_default: bool,
    pub repeats: bool,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    names: Vec<(Rc<str>, Value)>,
    outer: BTreeMap<String, Value>,
    pub events: Vec<Event>,
    pub because: Option<u32>,
    pub is_hit: bool,
    pub is_over: bool,
}

impl State {
    pub fn get(&self, name: &str) -> Value {
        let own = self
            .names
            .iter()
            .rev()
            .find(|(known, _)| **known == *name)
            .map(|(_, value)| *value);
        own.or_else(|| self.outer.get(name).copied()).unwrap_or(OTHER)
    }

    pub fn depth(&self) -> usize {
        self.names.len()
    }

    pub fn size(&self) -> usize {
        self.names.len() + self.outer.len() + self.events.len()
    }

    pub fn leave(&mut self, depth: usize) {
        self.names.truncate(depth);
    }

    pub fn bind(&mut self, name: String, value: Value) {
        self.names.push((name.into(), value));
    }

    pub fn set(&mut self, name: &str, value: Value) {
        match self.names.iter_mut().rev().find(|(known, _)| **known == *name) {
            Some((_, held)) => *held = value,
            None if value == OTHER => {
                self.outer.remove(name);
            }
            None => {
                self.outer.insert(name.to_string(), value);
            }
        }
    }

    pub fn reopened(self) -> State {
        State { is_over: false, ..self }
    }

    pub fn joined(self, other: State) -> State {
        let is_both_hit = self.is_hit == other.is_hit;
        match (self.is_over, other.is_over) {
            (true, false) => return other,
            (false, true) => return self,
            _ if !is_both_hit => return if self.is_hit { self } else { other },
            _ => {}
        }
        let shared = self.events.len().min(other.events.len());
        let same = |at: &usize| match (&self.events[*at], &other.events[*at]) {
            (Event::Ran(one), Event::Ran(two)) => Rc::ptr_eq(one, two),
            (Event::Read(one), Event::Read(two)) => Rc::ptr_eq(one, two),
            (Event::Skipped { called: one, .. }, Event::Skipped { called: two, .. }) => Rc::ptr_eq(one, two),
            (Event::Claimed { node: one, .. }, Event::Claimed { node: two, .. }) => one == two,
            _ => false,
        };
        let from = (0..shared).take_while(same).count();
        let names = self.names.iter().zip(&other.names);
        let names = names
            .map(|((name, one), (_, two))| (name.clone(), one.merged(*two)))
            .collect();
        let keys = self.outer.keys().chain(other.outer.keys());
        let held = |state: &State, key: &String| state.outer.get(key).copied().unwrap_or(OTHER);
        let merged = keys.map(|key| (key.clone(), held(&self, key).merged(held(&other, key))));
        let outer = merged.filter(|(_, value)| *value != OTHER).collect();
        let events = self.events.iter().chain(&other.events[from..]).cloned().collect();
        State {
            names,
            outer,
            events,
            ..self
        }
    }
}
