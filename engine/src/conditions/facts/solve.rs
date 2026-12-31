//! Asks the solver about a condition, with one budget for each unit.
use super::Fact;
use crate::conditions::node::Names;
use crate::solver::facts::{Quick, quick_verdict};
use crate::solver::{Options, Verdict, decide};
use crate::typescript::rules::logic_terms::{NamedTest, Term, ValueModel, key};
use std::collections::HashMap;
use std::fmt::Write;
use std::rc::Rc;

const UNIT_QUESTIONS: usize = 300;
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

/// All of a term that can change an answer.
fn write_question(term: &Term, question: &mut String) {
    write!(
        question,
        "{}{:?}{:?}{:?}{}{}",
        key(&Term::new(term.kind, term.value(), Vec::new())),
        term.model,
        term.bits,
        term.signed,
        u8::from(term.integer),
        term.children.len()
    )
    .expect("write");
    for child in &term.children {
        write_question(child, question);
    }
}

pub struct Solver {
    left: usize,
    answers: HashMap<String, Verdict>,
}

impl Default for Solver {
    fn default() -> Self {
        Solver {
            left: UNIT_QUESTIONS,
            answers: HashMap::new(),
        }
    }
}

impl Solver {
    fn decided(&mut self, conditions: &[&Term], query: &Term) -> Verdict {
        let mut question = String::new();
        for term in conditions.iter().chain([&query]) {
            write_question(term, &mut question);
            question.push('\n');
        }
        if let Some(known) = self.answers.get(&question) {
            return *known;
        }
        if self.left == 0 {
            return Verdict::Open;
        }
        self.left -= 1;
        let conditions: Vec<Term> = conditions.iter().map(|term| Term::clone(term)).collect();
        let answer = decide(&conditions, query, Options::default());
        self.answers.insert(question, answer);
        answer
    }

    pub fn solve(&mut self, conditions: &[&Term], query: &Term) -> Verdict {
        match quick_verdict(conditions, query) {
            Quick::Settled(verdict) => verdict,
            Quick::NeedsValues => self.decided(conditions, query),
        }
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
