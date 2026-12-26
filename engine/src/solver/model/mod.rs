mod sampled;
mod shown;
mod used;

pub use sampled::{sampled, simplified};

use super::formula::Bool;
use super::formula::encode::Encoding;
use super::formula::vectors::derived::Values;
use super::numbers::Rational;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Model {
    pub numbers: Vec<Rational>,
    pub flags: Vec<bool>,
}

pub fn flags_of(count: usize, assigned: &dyn Fn(usize) -> Option<bool>) -> Vec<bool> {
    (0..count).map(|flag| assigned(flag).unwrap_or(false)).collect()
}

pub fn refutes(model: &Model, facts: &[Rc<Bool>], asked: &Bool) -> bool {
    meets(model, facts, asked, false)
}

/// Whether every fact holds and the query is what `holds` says, worked out from the numbers alone.
pub fn meets(model: &Model, facts: &[Rc<Bool>], asked: &Bool, holds: bool) -> bool {
    let flag = |flag: usize| model.flags.get(flag).copied().unwrap_or(false);
    let mut numbers = model.numbers.clone();
    let values = Values {
        numbers: &mut numbers,
        flag: &flag,
    };
    facts.iter().all(|fact| values.truth(fact) == Some(true)) && values.truth(asked) == Some(holds)
}

pub fn explained(encoding: &Encoding, facts: &[Rc<Bool>], asked: &Rc<Bool>, model: &Model) -> Option<String> {
    if !refutes(model, facts, asked) {
        return None;
    }
    let read = used::read_by(encoding, facts, asked)?;
    Some(shown::text(encoding, &read, model))
}

#[cfg(test)]
mod replay;
#[cfg(test)]
mod tests;
