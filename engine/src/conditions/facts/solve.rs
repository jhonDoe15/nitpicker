//! Asks the solver about a condition, with one budget for each unit.
use super::Fact;
use crate::conditions::node::Names;
use crate::solver::asked::Asked;
use crate::solver::facts::question_text;
use crate::solver::{Counterexample, Options, Verdict, counterexample};
use crate::typescript::rules::logic_terms::{NamedTest, Term, ValueModel};
use std::collections::HashMap;
use std::fmt::Write;
use std::rc::Rc;

const MAX_FACTS: usize = 24;
const REASON_TRIES: usize = 6;

/// The facts that share a name with the condition, directly or through another fact, and of them the latest.
pub fn relevant(facts: &[Rc<Fact>], mut reached: Names) -> Vec<Rc<Fact>> {
    let mut kept = vec![false; facts.len()];
    loop {
        let joined: Vec<usize> = (0..facts.len())
            .filter(|at| !kept[*at] && facts[*at].names.iter().any(|name| reached.contains(name)))
            .collect();
        if joined.is_empty() {
            break;
        }
        for at in joined {
            kept[at] = true;
            reached.extend(facts[at].names.iter().cloned());
        }
    }
    let relevant: Vec<Rc<Fact>> = facts
        .iter()
        .zip(kept)
        .filter(|(_, kept)| *kept)
        .map(|(fact, _)| fact.clone())
        .collect();
    let first = relevant.len().saturating_sub(MAX_FACTS);
    relevant[first..].to_vec()
}

pub fn terms(facts: &[Rc<Fact>]) -> Vec<&Term> {
    facts.iter().map(|fact| &fact.term).collect()
}

fn model_reason(term: &Term) -> Option<&'static str> {
    let own = || match term.model? {
        ValueModel::Size => Some("a size or length is a whole number, never negative"),
        ValueModel::Index => Some("an index search returns -1 or a position"),
        ValueModel::Absolute => Some("an absolute value is never negative"),
        ValueModel::Random => Some("a random number is at least 0 and below 1"),
        ValueModel::Stable => None,
    };
    term.children.iter().find_map(model_reason).or_else(own)
}

/// Whether the term holds a value that has bounds without any fact.
pub fn has_models(term: &Term) -> bool {
    model_reason(term).is_some()
}

fn helpers_in<'t>(term: &'t Term, found: &mut Vec<&'t NamedTest>) {
    if let Some(helper) = term
        .helper
        .as_deref()
        .filter(|helper| found.iter().all(|known| known.name != helper.name))
    {
        found.push(helper);
    }
    for child in &term.children {
        helpers_in(child, found);
    }
}

fn helper_note(terms: &[&Term]) -> String {
    let mut helpers = Vec::new();
    for term in terms {
        helpers_in(term, &mut helpers);
    }
    helpers
        .iter()
        .fold(String::new(), |mut note, NamedTest { name, text }| {
            write!(note, ", and `{name}` tests `{text}`").expect("write");
            note
        })
}

#[derive(Default)]
pub struct Solver {
    asked: Asked,
    examples: HashMap<String, Option<String>>,
}

fn owned(conditions: &[&Term]) -> Vec<Term> {
    conditions.iter().map(|term| Term::clone(term)).collect()
}

impl Solver {
    /// The values that break the query although the conditions hold, or nothing when none do or the solver cannot
    /// tell. With `same_calls` two equal calls return the same value.
    pub fn counterexample(&mut self, conditions: &[&Term], query: &Term, same_calls: bool) -> Option<String> {
        let question = format!("{same_calls} {}", question_text(conditions, query));
        if let Some(known) = self.examples.get(&question) {
            return known.clone();
        }
        if !self.asked.spend() {
            return None;
        }
        let options = Options {
            same_calls,
            non_zero_divisors: true,
            ..Options::default()
        };
        let found = match counterexample(&owned(conditions), query, options) {
            Counterexample::Found(values) => Some(values),
            Counterexample::Impossible | Counterexample::Unsettled => None,
        };
        self.examples.insert(question, found.clone());
        found
    }

    pub fn solve(&mut self, conditions: &[&Term], query: &Term) -> Verdict {
        self.asked.solve(conditions, query)
    }

    /// Why the query has the verdict: a known bound, or the latest fact that decides it alone.
    pub fn reason(&mut self, facts: &[Rc<Fact>], query: &Term, verdict: Verdict) -> String {
        if let Some(reason) = model_reason(query)
            && self.solve(&[], query) == verdict
        {
            return format!("{reason}{}", helper_note(&[query]));
        }
        let mut latest = facts.iter().rev().take(REASON_TRIES);
        match latest.find(|fact| self.solve(&[&fact.term], query) == verdict) {
            Some(fact) => format!("{}{}", fact.reason, helper_note(&[query, &fact.term])),
            None => format!("the conditions before it decide it together{}", helper_note(&[query])),
        }
    }
}
