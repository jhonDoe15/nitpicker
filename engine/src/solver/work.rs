//! How much one question may cost, counted by its size and not by a clock, so that an answer is the same everywhere.
use crate::typescript::rules::logic_terms::Term;
use std::cell::Cell;

pub const WORK_LIMIT: u64 = 200_000_000;
/// How many formula parts can be looked at in the time one term of a sum takes.
const WORK_PER_TERM: usize = 8;

/// What is left of the work one question may cost: parts of its formula looked at and terms of its sums handled.
/// A step of the search over a long question costs far more than one over a short question, which steps do not say.
pub struct Work(Cell<u64>);

impl Work {
    pub fn new(limit: u64) -> Work {
        Work(Cell::new(limit))
    }

    pub fn charge(&self, parts: usize) {
        self.0.set(self.0.get().saturating_sub(parts as u64));
    }

    pub fn charge_terms(&self, terms: usize) {
        self.charge(terms.saturating_mul(WORK_PER_TERM));
    }

    pub fn is_spent(&self) -> bool {
        self.0.get() == 0
    }
}

pub struct Budget<'a> {
    pub left: u64,
    pub work: &'a Work,
}

impl Budget<'_> {
    pub fn spend(&mut self) -> bool {
        self.left = self.left.saturating_sub(1);
        self.left > 0 && !self.work.is_spent()
    }
}

/// How many parts a term has, and how many the parts inside each of its parts add up to: every part is named by its
/// text.
pub fn parts_within(term: &Term) -> (usize, usize) {
    let inner = term.children.iter().map(parts_within);
    let (parts, within) = inner.fold((1, 0), |sum, next| (sum.0 + next.0, sum.1 + next.1));
    (parts, within + parts)
}
