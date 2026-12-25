pub mod declared;
pub mod join;
mod migrations;
mod sources;
pub mod unique;

use super::calls::Called;
use crate::rust::rules::per_item::graph::called;
use crate::rust::rules::support::{View, arguments, callee, receiver};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub path: Option<String>,
    pub name: String,
    pub count: usize,
    pub is_method: bool,
}

impl Key {
    pub fn of(view: &View, call: u32) -> Key {
        Key {
            path: called(view, call),
            name: callee(view, call).unwrap_or_default().to_string(),
            count: arguments(view, call).len(),
            is_method: receiver(view, call).is_some(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Harm {
    Skipped { relied: usize },
    Again,
    Replaced,
}

#[derive(Clone, Debug)]
pub struct Wrong {
    pub shown: String,
    pub line: usize,
    pub harm: Harm,
    pub target: Option<Key>,
    pub table: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Drop {
    pub at: (usize, usize),
    pub shown: String,
    pub read: Option<Key>,
    pub is_certain: bool,
    pub asked: HashSet<String>,
    pub wrong: Option<Wrong>,
    pub handed_by: Option<Key>,
}

#[derive(Clone, Debug)]
pub struct Use {
    pub of: Key,
    pub is_unwrapped: bool,
    pub wrong: Option<Wrong>,
    pub handed_by: Option<Key>,
}

#[derive(Clone, Debug)]
pub struct Declared {
    pub key: Key,
    pub gives_result: bool,
    pub is_of_a_trait: bool,
    pub cannot_fail: bool,
    pub allows_duplicates: bool,
    pub only_inserts: bool,
    pub makes: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Facts {
    pub file: String,
    pub drops: Vec<Drop>,
    pub uses: Vec<Use>,
    pub declared: Vec<Declared>,
}

pub fn shown(called: &Called) -> String {
    if called.is_query() {
        "this query".to_string()
    } else {
        called.shown()
    }
}
