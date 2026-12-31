//! What is known where a condition is tested: earlier conditions that held or failed, each with why it is known.
pub mod effects;
pub mod opaque;
pub mod solve;
pub mod terms;

use super::node::{Names, Tree};
use crate::typescript::rules::logic_terms::{Term, not};
use effects::{names_of, reads_members};
use std::rc::Rc;
use terms::{TermScope, term_of};

pub struct Fact {
    pub term: Term,
    pub names: Names,
    pub reads_members: bool,
    pub reason: String,
    /// Whether only an `assert` says so, which may be off at run time.
    pub assertion: bool,
}

pub type Facts = Rc<Vec<Rc<Fact>>>;

/// The fact that the condition holds or fails, or none when the solver cannot read the condition.
pub fn fact(node: &Tree, scope: &TermScope, holds: bool, reason: impl FnOnce() -> String) -> Option<Rc<Fact>> {
    let condition = term_of(node, scope)?;
    Some(Rc::new(Fact {
        term: if holds { condition } else { not(condition) },
        names: names_of(node),
        reads_members: reads_members(node),
        reason: reason(),
        assertion: false,
    }))
}

pub fn joined(facts: &Facts, more: impl IntoIterator<Item = Rc<Fact>>) -> Facts {
    let mut more = more.into_iter().peekable();
    if more.peek().is_none() {
        return facts.clone();
    }
    Rc::new(facts.iter().cloned().chain(more).collect())
}
