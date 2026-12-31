use super::Tables;
use crate::rust::rules::per_item::batch::around::order::{inserted_tables, read_tables, takes_locks, written_tables};
use crate::rust::rules::per_item::batch::around::place::{first_other_work, is_other_work};
use crate::rust::rules::per_item::graph::Holders;
use crate::rust::rules::per_item::shape::deferred::Memo;
use crate::rust::rules::support::{View, outer_function};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Names {
    pub holders: Holders,
    pub memo: Memo,
    /// The functions whose tables are known, or that take locks: their other calls add nothing.
    settled: HashSet<u32>,
    /// Per function, the node that was other work for the last of its queries that had any.
    busy: HashMap<u32, u32>,
}

/// The tables of a function that does nothing but query, by its name; once per function.
pub fn only_queries(view: &View, call: u32, names: &mut Names) -> Option<(String, Tables)> {
    let function = outer_function(view, call).filter(|function| !names.settled.contains(function))?;
    let busy = names.busy.get(&function);
    if busy.is_some_and(|node| is_other_work(view, function, call, *node)) {
        return None;
    }
    let locks = takes_locks(view, function);
    if let Some(node) = first_other_work(view, function, call).filter(|_| !locks) {
        names.busy.insert(function, node);
        return None;
    }
    names.settled.insert(function);
    if locks {
        return None;
    }
    let (writes, reads) = (written_tables(view, function), read_tables(view, function));
    let tables = Tables {
        writes,
        reads,
        inserts: inserted_tables(view, function),
    };
    Some((names.holders.of(view, call)?, tables))
}
