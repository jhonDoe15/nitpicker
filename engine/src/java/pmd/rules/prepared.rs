//! The rules of a request ready to run, kept per distinct rule definition across requests: each module writes its
//! own `include` and `exclude` path patterns, so scopes are built per request while compiled queries and thread
//! copies are reused across every module of a build.
mod copies;
mod key;

use super::compiled::Compiled;
use super::scope::Scopes;
use super::{Written, refuse, shared_concept};
use crate::java::pmd::coded;
use crate::java::pmd::xpath::parse::Parser;
use crate::java::pmd::xpath::vouched::{self, Facts};
pub use copies::Copies;
use key::{RuleKey, hash_rule, same_rule};
use rustc_hash::{FxHashMap, FxHashSet};
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

/// Cap on cached distinct rules per process, well above every shipped and project ruleset combined.
const MAX_KEPT_RULES: usize = 2048;

pub(super) struct CachedRule {
    pub(super) compiled: Compiled,
    reason: Option<String>,
    outside: Option<String>,
    facts: Facts,
    #[cfg(test)]
    pub(super) copies_made: AtomicUsize,
}

pub(super) struct Entry {
    pub(super) slot: Option<usize>,
    vouch: bool,
    pub(super) rule: Arc<CachedRule>,
}

/// Per rule, in the order of the list: the cached compiled rule, the files it runs on and why it is held back.
pub struct Prepared {
    pub(super) epoch: u64,
    pub(super) entries: Vec<Entry>,
    pub scopes: Scopes,
    /// Why a vouched rule is handed back whatever the file is, found when the list is read.
    pub held: Vec<Option<String>>,
}

impl Prepared {
    pub fn none() -> Prepared {
        Prepared {
            epoch: 0,
            entries: Vec::new(),
            scopes: Scopes::default(),
            held: Vec::new(),
        }
    }

    pub fn name(&self, at: usize) -> &str {
        &self.entries[at].rule.compiled.name
    }

    pub fn is_vouched(&self, at: usize) -> bool {
        self.entries[at].vouch
    }

    /// What the queries use, for `--debug xpath-vouched-out`.
    pub fn used(&self) -> Facts {
        let mut used = Facts::default();
        for entry in &self.entries {
            used.merge(entry.rule.facts.clone());
        }
        used
    }

    pub fn with_copies<R>(&self, covering: &[bool], work: impl FnOnce(&Copies<'_>) -> R) -> R {
        copies::with_copies(self, covering, work)
    }
}

#[derive(Default)]
struct Store {
    epoch: u64,
    count: usize,
    by_hash: FxHashMap<u64, Vec<(RuleKey, usize, Arc<CachedRule>)>>,
    #[cfg(test)]
    prepared_rules: usize,
}

impl Store {
    fn lookup(&self, hash: u64, rule: &Written) -> Option<(usize, Arc<CachedRule>)> {
        self.by_hash
            .get(&hash)?
            .iter()
            .find_map(|(key, slot, cached)| key.matches(rule).then(|| (*slot, cached.clone())))
    }

    fn distinct_counts(&self, selected: &[&Written], hashes: &[u64]) -> (usize, usize) {
        let mut hits = FxHashSet::default();
        let mut missing: FxHashMap<u64, Vec<&Written>> = FxHashMap::default();
        let mut missing_count = 0;
        for (rule, &hash) in selected.iter().zip(hashes) {
            if let Some((slot, _)) = self.lookup(hash, rule) {
                hits.insert(slot);
            } else {
                let bucket = missing.entry(hash).or_default();
                if !bucket.iter().any(|seen| same_rule(seen, rule)) {
                    bucket.push(rule);
                    missing_count += 1;
                }
            }
        }
        (hits.len(), missing_count)
    }

    fn prepare(&mut self, selected: &[&Written], limit: usize) -> Result<Prepared, String> {
        let hashes: Vec<u64> = selected.iter().map(|rule| hash_rule(rule)).collect();
        let (distinct_hits, distinct_missing) = self.distinct_counts(selected, &hashes);
        if self.count > 0 && self.count + distinct_missing > limit && distinct_hits < limit {
            self.by_hash.clear();
            self.count = 0;
            self.epoch += 1;
        }
        let mut entries = Vec::with_capacity(selected.len());
        let mut scopes = Scopes::default();
        let mut held = Vec::with_capacity(selected.len());
        for (rule, hash) in selected.iter().zip(hashes) {
            let (slot, cached) = match self.lookup(hash, rule) {
                Some((slot, cached)) => (Some(slot), cached),
                None => {
                    let compiled = compile_one(rule)?;
                    #[cfg(test)]
                    {
                        self.prepared_rules += 1;
                    }
                    let cached = Arc::new(compiled);
                    if self.count < limit {
                        let slot = self.count;
                        self.count += 1;
                        self.by_hash
                            .entry(hash)
                            .or_default()
                            .push((RuleKey::of(rule), slot, cached.clone()));
                        (Some(slot), cached)
                    } else {
                        (None, cached)
                    }
                }
            };
            let scope_error = match scopes.add(rule) {
                Ok(()) => None,
                Err(problem) => {
                    if !rule.vouch {
                        return Err(format!(
                            "rule {} has a path pattern that cannot be read: {problem}",
                            rule.name
                        ));
                    }
                    scopes.add_everywhere();
                    Some(format!("path pattern cannot be read: {problem}"))
                }
            };
            held.push(if rule.vouch {
                cached.reason.clone().or(scope_error).or_else(|| cached.outside.clone())
            } else {
                None
            });
            entries.push(Entry {
                slot,
                vouch: rule.vouch,
                rule: cached,
            });
        }
        Ok(Prepared {
            epoch: self.epoch,
            entries,
            scopes,
            held,
        })
    }
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::default()));

/// The rules of a list, narrowed to the names of `only`.
pub fn of(listed: &[Written], only: Option<&[String]>) -> Prepared {
    let selected: Vec<&Written> = listed
        .iter()
        .filter(|rule| only.is_none_or(|only| only.contains(&rule.name)))
        .collect();
    for rule in &selected {
        if !rule.port.is_empty() && coded::port(&rule.port).is_none() {
            refuse(&format!("rule {} names {}, which has no port", rule.name, rule.port));
        }
    }
    for rule in &selected {
        shared_concept(rule);
    }
    let result = {
        let mut store = STORE.lock().unwrap_or_else(PoisonError::into_inner);
        store.prepare(&selected, MAX_KEPT_RULES)
    };
    result.unwrap_or_else(|problem| refuse(&problem))
}

fn compile_one(rule: &Written) -> Result<CachedRule, String> {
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
        reading.reject(&format!("rule {}: {problem}", rule.name), problem)?;
    }
    let compiled = reading.queries()?;
    let outside = rule.vouch.then(|| vouched::outside(&reading.facts)).flatten();
    Ok(CachedRule {
        compiled,
        reason: reading.reason,
        outside,
        facts: reading.facts,
        #[cfg(test)]
        copies_made: AtomicUsize::new(0),
    })
}

/// A rule while it is read: the first reason to hand it back, and what its queries use.
struct Reading<'r> {
    rule: &'r Written,
    reason: Option<String>,
    facts: Facts,
}

impl Reading<'_> {
    /// A vouched rule with a problem is handed back to PMD; any other ends the run.
    fn reject(&mut self, refusal: &str, reason: String) -> Result<(), String> {
        if !self.rule.vouch {
            return Err(refusal.to_string());
        }
        self.reason.get_or_insert(reason);
        Ok(())
    }

    fn queries(&mut self) -> Result<Compiled, String> {
        let rule = self.rule;
        let suppress = (!rule.suppress.trim().is_empty())
            .then(|| Parser::parse(&rule.suppress, Vec::new()).map(|(query, _)| query));
        if !rule.port.is_empty() {
            return Ok(Compiled::new(rule, Err(String::new()), suppress));
        }
        let names = rule.properties.keys().cloned().collect();
        let query = Parser::parse(&rule.xpath, names).map(|(query, _)| query);
        match &query {
            Ok(query) => vouched::used(query, &mut self.facts),
            Err(problem) => {
                let refusal = format!("rule {} has a query that cannot be read: {problem}", rule.name);
                self.reject(&refusal, format!("query cannot be read: {problem}"))?;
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
        Ok(Compiled::new(rule, query, suppress))
    }
}

#[cfg(test)]
mod tests;
