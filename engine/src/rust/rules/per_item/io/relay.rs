use super::Names;
use crate::rust::rules::methods::called;
use crate::rust::rules::per_item::batch::Statement;
use crate::rust::rules::per_item::batch::around::place::{one_off, other_work, passed_on, returned};
use crate::rust::rules::per_item::batch::helper::{Helper, parameters};
use crate::rust::rules::per_item::batch::miss::asks_elsewhere;
use crate::rust::rules::per_item::queries::library;
use crate::rust::rules::per_item::shape::deferred::deferred;
use crate::rust::rules::per_item::shape::recorded::own_transaction;
use crate::rust::rules::support::{View, arguments, bound, calls, outer_function, reads};
use std::collections::HashMap;

const LONG: usize = 600;
const HOPS: usize = 4;

pub struct Relay {
    pub target: String,
    keeps_a_failure: bool,
    asks_elsewhere: bool,
    gives: Vec<Vec<usize>>,
}

fn gives(view: &View, function: u32, call: u32) -> Vec<Vec<usize>> {
    let names: Vec<Vec<String>> = parameters(view, function)
        .into_iter()
        .map(|parameter| {
            view.field(parameter, "pattern")
                .map(|pattern| bound(view, pattern))
                .unwrap_or_default()
        })
        .collect();
    let read = |given: u32| {
        let taken = names
            .iter()
            .enumerate()
            .filter(|(_, own)| own.iter().any(|name| reads(view, given, name)));
        taken.map(|(at, _)| at).collect()
    };
    arguments(view, call).into_iter().map(read).collect()
}

pub fn relay(view: &View, call: u32, names: &mut Names) -> Option<(String, Relay)> {
    let function = outer_function(view, call)?;
    if view.below(function).nth(LONG).is_some() {
        return None;
    }
    let gives = gives(view, function, call);
    if gives.iter().all(Vec::is_empty) {
        return None;
    }
    let target = called(view, call)?;
    let queries = calls(view, function)
        .into_iter()
        .any(|inner| library(view, inner).is_some());
    let left = deferred(view, call) || names.memo.covers(view, call) || own_transaction(view, call);
    if queries || left || one_off(view, call) || !other_work(view, function, call).is_empty() {
        return None;
    }
    let relay = Relay {
        target,
        keeps_a_failure: passed_on(view, call) || returned(view, function, call),
        asks_elsewhere: asks_elsewhere(view, function, call),
        gives,
    };
    Some((names.holders.of(view, call)?, relay))
}

impl Relay {
    fn helper(&self, inner: &Helper) -> Option<Helper> {
        let lookup = inner.statement == Statement::Lookup;
        let mut keys: Vec<usize> = inner
            .keys
            .iter()
            .filter_map(|at| self.gives.get(*at))
            .flatten()
            .copied()
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let kept = if lookup {
            !self.asks_elsewhere
        } else {
            self.keeps_a_failure
        };
        (kept && !keys.is_empty()).then(|| Helper { keys, ..inner.clone() })
    }
}

pub fn follow(helpers: &mut HashMap<String, Helper>, relays: &[&(String, Relay)]) {
    for _ in 0..HOPS {
        let open = relays.iter().filter(|(name, _)| !helpers.contains_key(name));
        let more: Vec<(String, Helper)> = open
            .filter_map(|(name, relay)| Some((name.clone(), relay.helper(helpers.get(&relay.target)?)?)))
            .collect();
        if more.is_empty() {
            return;
        }
        helpers.extend(more);
    }
}
