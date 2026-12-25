use crate::typescript::value_flow::Value;
use crate::typescript::value_flow::machine::{Machine, Rules};
use oxc_ast::ast::Statement;
use oxc_semantic::SymbolId;
use std::collections::{HashMap, HashSet};

type Key = (usize, SymbolId);

pub(in crate::typescript::value_flow::machine) type Env<'a> = HashMap<Key, Value<'a>>;

pub(in crate::typescript::value_flow::machine) type Journal<'a> = Vec<(Key, Option<Value<'a>>)>;

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub(in crate::typescript::value_flow::machine) fn set(&mut self, key: Key, value: Value<'a>) {
        let old = self.env.insert(key, value);
        self.journal.push((key, old));
    }

    pub(super) fn apart(&mut self, run: impl FnOnce(&mut Self) -> bool) -> (Env<'a>, bool) {
        let mark = self.journal.len();
        let exits = run(self);
        let mut changed = Env::new();
        while self.journal.len() > mark {
            let Some((key, old)) = self.journal.pop() else {
                break;
            };
            if let Some(last) = self.env.get(&key) {
                changed.entry(key).or_insert_with(|| last.clone());
            }
            match old {
                Some(old) => self.env.insert(key, old),
                None => self.env.remove(&key),
            };
        }
        (changed, exits)
    }

    pub(super) fn join(&mut self, ends: Vec<Env<'a>>) {
        let keys: HashSet<Key> = ends.iter().flat_map(|end| end.keys().copied()).collect();
        for key in keys {
            let start = self.env.get(&key);
            let found = ends.iter().filter_map(|end| end.get(&key).or(start)).cloned();
            if let Some(value) = found.reduce(Value::either) {
                self.set(key, value);
            }
        }
    }

    pub(super) fn repeat(&mut self, body: &'a Statement<'a>) {
        let (changed, _) = self.apart(|machine| machine.statement(body));
        self.join(vec![Env::new(), changed]);
    }
}
