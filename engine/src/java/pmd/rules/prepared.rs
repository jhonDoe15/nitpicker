//! The rules of a request ready to run, kept for later requests with the same rules: a build asks for them once per
//! module.
use super::compiled::Compiled;
use super::scope::Scopes;
use super::{Written, refuse, shared_concept};
use crate::java::pmd::coded;
use crate::java::pmd::xpath::parse::Parser;
use crate::java::pmd::xpath::vouched::{self, Facts};
use std::sync::PoisonError;
use std::sync::{Arc, Mutex};

/// A build asks for one list for its main sources and one for its tests. Each thread copy takes megabytes.
const KEPT_SETS: usize = 2;

/// Per rule, in the order of the list: the rule as written, compiled, the files it runs on and why it is held back.
pub struct Prepared {
    pub written: Vec<Written>,
    pub compiled: Vec<Compiled>,
    pub scopes: Scopes,
    /// Why a vouched rule is handed back whatever the file is, found when the list is read.
    pub held: Vec<Option<String>>,
    /// What the queries use, for `--debug xpath-vouched-out`.
    pub used: Facts,
    /// Tells the thread copies of two sets apart.
    pub id: u64,
    /// Copies of `compiled` that no thread uses now, at most one per core. The threads of a request end with it, the
    /// copies do not.
    idle: Mutex<Vec<Vec<Compiled>>>,
}

impl Prepared {
    /// No rules, with a number of their own: the thread copies of another set must never pass for theirs.
    pub fn none() -> Arc<Prepared> {
        Arc::new(prepare(Vec::new()))
    }

    /// A copy of the compiled rules for one thread, which comes back when that thread ends.
    pub fn lend(self: &Arc<Prepared>) -> Lent {
        let idle = self.idle.lock().ok().and_then(|mut idle| idle.pop());
        Lent {
            copy: idle.unwrap_or_else(|| self.compiled.iter().map(Compiled::copy).collect()),
            home: self.clone(),
        }
    }
}

pub struct Lent {
    copy: Vec<Compiled>,
    home: Arc<Prepared>,
}

impl std::ops::Deref for Lent {
    type Target = [Compiled];
    fn deref(&self) -> &[Compiled] {
        &self.copy
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        let most = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        if let Some(mut idle) = self.home.idle.lock().ok().filter(|idle| idle.len() < most) {
            idle.push(std::mem::take(&mut self.copy));
        }
    }
}

struct Entry {
    listed: Arc<Vec<Written>>,
    only: Option<Vec<String>>,
    prepared: Arc<Prepared>,
}

static KEPT: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// The rules of a list, narrowed to the names of `only`. The set used longest ago is dropped first.
pub fn of(listed: &Arc<Vec<Written>>, only: Option<Vec<String>>) -> Arc<Prepared> {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let entry = if let Some(at) = kept
        .iter()
        .position(|entry| Arc::ptr_eq(&entry.listed, listed) && entry.only == only)
    {
        kept.remove(at)
    } else {
        let named = |rule: &&Written| only.as_ref().is_none_or(|only| only.contains(&rule.name));
        let prepared = Arc::new(prepare(listed.iter().filter(named).cloned().collect()));
        Entry {
            listed: listed.clone(),
            only,
            prepared,
        }
    };
    let prepared = entry.prepared.clone();
    if kept.len() >= KEPT_SETS {
        kept.remove(0);
    }
    kept.push(entry);
    prepared
}

fn prepare(written: Vec<Written>) -> Prepared {
    for rule in &written {
        if !rule.port.is_empty() && coded::port(&rule.port).is_none() {
            refuse(&format!("rule {} names {}, which has no port", rule.name, rule.port));
        }
    }
    for rule in &written {
        shared_concept(rule);
    }
    let mut held = Vec::new();
    let mut used = Facts::default();
    let mut scopes = Scopes::default();
    let mut compiled = Vec::new();
    for rule in &written {
        let mut reading = Reading {
            rule,
            reason: None,
            facts: Facts::default(),
        };
        let mut values = rule
            .properties
            .iter()
            .map(|(name, property)| (name.as_str(), property.value.as_str()));
        if let Some(problem) = coded::property_problem(&rule.port, &mut values) {
            reading.reject(&format!("rule {}: {problem}", rule.name), problem);
        }
        compiled.push(reading.queries());
        if let Err(problem) = scopes.add(rule) {
            let refusal = format!("rule {} has a path pattern that cannot be read: {problem}", rule.name);
            reading.reject(&refusal, format!("path pattern cannot be read: {problem}"));
            scopes.add_everywhere();
        }
        let reason = reading.reason;
        held.push(if rule.vouch {
            reason.or_else(|| vouched::outside(&reading.facts))
        } else {
            None
        });
        used.merge(reading.facts);
    }
    Prepared {
        written,
        compiled,
        scopes,
        held,
        used,
        id: crate::engine::request::cache::next_number(),
        idle: Default::default(),
    }
}

/// A rule while it is read: the first reason to hand it back, and what its queries use.
struct Reading<'r> {
    rule: &'r Written,
    reason: Option<String>,
    facts: Facts,
}

impl Reading<'_> {
    /// A vouched rule with a problem is handed back to PMD; any other ends the run.
    fn reject(&mut self, refusal: &str, reason: String) {
        if !self.rule.vouch {
            refuse(refusal);
        }
        self.reason.get_or_insert(reason);
    }

    fn queries(&mut self) -> Compiled {
        let rule = self.rule;
        let suppress = (!rule.suppress.trim().is_empty())
            .then(|| Parser::parse(&rule.suppress, Vec::new()).map(|(query, _)| query));
        if !rule.port.is_empty() {
            return Compiled::new(rule, Err(String::new()), suppress);
        }
        let names = rule.properties.keys().cloned().collect();
        let query = Parser::parse(&rule.xpath, names).map(|(query, _)| query);
        match &query {
            Ok(query) => vouched::used(query, &mut self.facts),
            Err(problem) => {
                let refusal = format!("rule {} has a query that cannot be read: {problem}", rule.name);
                self.reject(&refusal, format!("query cannot be read: {problem}"));
            }
        }
        match &suppress {
            Some(Ok(query)) => vouched::used(query, &mut self.facts),
            Some(Err(problem)) => {
                let reason = format!("suppress query cannot be read: {problem}");
                self.reason.get_or_insert(reason);
            }
            None => {}
        }
        Compiled::new(rule, query, suppress)
    }
}

#[cfg(test)]
mod tests;
