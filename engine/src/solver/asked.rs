//! The questions a rule asks the solver about one function: a limited number of them, and none asked twice.
use super::facts::{Quick, question_text, quick_verdict};
use super::{Options, Verdict, decide};
use crate::typescript::rules::logic_terms::Term;
use std::borrow::Borrow;
use std::collections::HashMap;

const UNIT_QUESTIONS: usize = 300;

/// The solver runs that one function may cost; an answer already given costs nothing again.
pub struct Asked {
    left: usize,
    answers: HashMap<String, Verdict>,
}

impl Default for Asked {
    fn default() -> Self {
        Asked::allowing(UNIT_QUESTIONS)
    }
}

impl Asked {
    pub fn allowing(questions: usize) -> Self {
        Asked {
            left: questions,
            answers: HashMap::new(),
        }
    }

    /// Whether the solver may run once more, which this counts.
    pub fn spend(&mut self) -> bool {
        let allowed = self.left > 0;
        self.left = self.left.saturating_sub(1);
        allowed
    }

    pub fn decide<Condition: Borrow<Term>>(&mut self, conditions: &[Condition], query: &Term) -> Verdict {
        let question = question_text(conditions, query);
        if let Some(known) = self.answers.get(&question) {
            return *known;
        }
        if !self.spend() {
            return Verdict::Open;
        }
        let conditions: Vec<Term> = conditions.iter().map(|term| term.borrow().clone()).collect();
        let answer = decide(&conditions, query, Options::default());
        self.answers.insert(question, answer);
        answer
    }

    /// The truth table first, the solver only when values matter.
    pub fn solve<Condition: Borrow<Term>>(&mut self, conditions: &[Condition], query: &Term) -> Verdict {
        match quick_verdict(conditions, query) {
            Quick::Settled(verdict) => verdict,
            Quick::NeedsValues => self.decide(conditions, query),
        }
    }
}
