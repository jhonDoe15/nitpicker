use super::{Found, ID, Repeated, Tables, relay};
use crate::engine::finding::Finding;
use crate::rust::rules::methods::Index;
use crate::rust::rules::per_item::batch::Statement;
use crate::rust::rules::per_item::batch::callers::{Given, Parameter};
use crate::rust::rules::per_item::batch::helper::Helper;
use crate::rust::rules::per_item::graph::{Site, declared_twice};
use std::collections::{BTreeMap, HashMap, HashSet};

pub fn finding(file: &str, site: &Site, message: String) -> Finding {
    Finding {
        file: file.to_string(),
        line: site.line,
        column: site.column,
        rule: ID.to_string(),
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    }
}

fn resolve_all(index: &Index, names: &mut Vec<String>) {
    *names = names.iter().filter_map(|name| index.resolve(name)).collect();
}

fn resolve(files: &mut BTreeMap<String, Found>) {
    let facts: Vec<_> = files.values().map(|found| found.facts.clone()).collect();
    let index = Index::of(facts.iter());
    for found in files.values_mut() {
        found.relays.retain_mut(|(_, relay)| {
            let target = index.resolve(&relay.target);
            relay.target = target.clone().unwrap_or_default();
            target.is_some()
        });
        for query in &mut found.direct {
            query
                .beside
                .iter_mut()
                .for_each(|other| *other = other.take().and_then(|name| index.resolve(&name)));
            resolve_all(&index, &mut query.calls);
            resolve_all(&index, &mut query.id_given_to);
        }
        found.repeated.retain_mut(|call| {
            let target = index.resolve(&call.target);
            call.target = target.clone().unwrap_or_default();
            call.beside
                .iter_mut()
                .for_each(|other| *other = other.take().and_then(|name| index.resolve(&name)));
            resolve_all(&index, &mut call.calls);
            resolve_all(&index, &mut call.id_given_to);
            target.is_some()
        });
    }
}

struct Judge<'f> {
    twice: HashSet<String>,
    helpers: HashMap<String, Helper>,
    querying: HashMap<&'f String, &'f Tables>,
    given: Vec<&'f Given>,
}

fn touches(tables: &[String], table: Option<&String>) -> bool {
    table.is_some_and(|one| tables.contains(one))
}

impl<'f> Judge<'f> {
    fn of(files: &'f BTreeMap<String, Found>) -> Judge<'f> {
        let twice = declared_twice(files.values().flat_map(|found| &found.declared));
        let once = |name: &String| !twice.contains(name);
        let mut helpers: HashMap<String, Helper> = files
            .values()
            .flat_map(|found| &found.helpers)
            .filter(|(name, _)| once(name))
            .cloned()
            .collect();
        let relays: Vec<_> = files
            .values()
            .flat_map(|found| &found.relays)
            .filter(|(name, _)| once(name))
            .collect();
        relay::follow(&mut helpers, &relays);
        let querying = files
            .values()
            .flat_map(|found| &found.querying)
            .map(|(name, tables)| (name, tables));
        Judge {
            helpers,
            querying: querying.filter(|(name, _)| once(name)).collect(),
            given: files.values().flat_map(|found| &found.given).collect(),
            twice,
        }
    }

    fn read_back(&self, calls: &[String], writes: Option<&String>) -> bool {
        calls
            .iter()
            .filter_map(|name| self.querying.get(name))
            .any(|other| touches(&other.reads, writes))
    }

    fn twice_inserted(&self, calls: &[String], inserts: &[String], table: Option<&String>) -> bool {
        let known = calls.iter().filter_map(|name| self.querying.get(name));
        let all = known.flat_map(|other| &other.inserts).chain(inserts);
        table.is_some_and(|table| all.filter(|one| *one == table).count() > 1)
    }

    fn queries(&self, names: &[String]) -> bool {
        names.iter().any(|name| self.querying.contains_key(name))
    }

    fn alone(&self, beside: &[Option<String>], reads: Option<&String>) -> bool {
        beside.iter().all(|other| {
            let tables = other.as_ref().and_then(|name| self.querying.get(name));
            tables.is_some_and(|other| !touches(&other.writes, reads))
        })
    }

    fn written(&self, list: Option<&Parameter>) -> bool {
        list.is_some_and(|list| {
            let mut callers = self
                .given
                .iter()
                .filter(|given| given.function == list.function)
                .peekable();
            callers.peek().is_some() && callers.all(|given| given.written_out.get(list.at) == Some(&true))
        })
    }

    fn helper(&self, call: &Repeated) -> Option<&Helper> {
        let helper = self
            .helpers
            .get(&call.target)
            .filter(|helper| call.runs_per_item(helper))?;
        let inserted = helper.writes.as_ref().filter(|_| helper.statement == Statement::Insert);
        let again = inserted.is_some() && self.queries(&call.id_given_to);
        let left = self.twice.contains(&call.target)
            || self.written(call.list.as_ref())
            || self.read_back(&call.calls, helper.writes.as_ref())
            || again
            || self.twice_inserted(&call.calls, &call.inserts, inserted);
        (!left && self.alone(&call.beside, helper.reads.as_ref())).then_some(helper)
    }
}

pub fn judge(mut files: BTreeMap<String, Found>, out: &mut Vec<Finding>) {
    resolve(&mut files);
    let judge = Judge::of(&files);
    for (file, found) in &files {
        for query in &found.direct {
            let left = judge.written(query.list.as_ref())
                || judge.read_back(&query.calls, query.writes.as_ref())
                || judge.twice_inserted(&query.calls, &query.inserts, query.inserted.as_ref())
                || judge.queries(&query.id_given_to);
            if !left && judge.alone(&query.beside, query.reads.as_ref()) {
                out.push(finding(file, &query.site, query.message.clone()));
            }
        }
        for call in &found.repeated {
            if let Some(helper) = judge.helper(call) {
                out.push(finding(file, &call.site, call.message(helper)));
            }
        }
        out.extend(
            found
                .trees
                .iter()
                .map(|(site, message)| finding(file, site, message.clone())),
        );
    }
}
