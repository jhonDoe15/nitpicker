//! Linear arithmetic over numbers that are real or whole: is a set of bounds on sums satisfiable?
mod equalities;
mod integers;
mod simplex;
mod split;

use super::Budget;
use super::numbers::Rational;
use equalities::without_equalities;
use std::collections::{BTreeMap, HashSet};

pub use integers::{never_zero, tightened};
pub use simplex::model_of;
pub use split::feasible;

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Linear {
    pub terms: BTreeMap<usize, Rational>,
    pub constant: Rational,
}

impl Linear {
    pub fn scaled(&self, factor: &Rational) -> Linear {
        Linear {
            terms: self
                .terms
                .iter()
                .map(|(variable, weight)| (*variable, weight.mul(factor)))
                .collect(),
            constant: self.constant.mul(factor),
        }
    }

    pub fn negated(&self) -> Linear {
        self.scaled(&Rational::whole(-1))
    }

    pub fn value_at(&self, model: &[Rational]) -> Rational {
        self.terms
            .iter()
            .fold(self.constant.clone(), |sum, (variable, weight)| {
                sum.add(&weight.mul(&model[*variable]))
            })
    }

    pub fn plus_constant(&self, extra: &Rational) -> Linear {
        Linear {
            terms: self.terms.clone(),
            constant: self.constant.add(extra),
        }
    }

    pub fn of_variable(variable: usize) -> Linear {
        Linear {
            terms: BTreeMap::from([(variable, Rational::one())]),
            constant: Rational::zero(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Relation {
    AtMost,
    Below,
    Equal,
}

/// `form relation 0`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Constraint {
    pub form: Linear,
    pub relation: Relation,
}

impl Constraint {
    pub fn holds_for_constant(&self) -> bool {
        match self.relation {
            Relation::AtMost => !self.form.constant.is_positive(),
            Relation::Below => self.form.constant.is_negative(),
            Relation::Equal => self.form.constant.is_zero(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Satisfiable,
    Unsatisfiable,
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Found {
    Model(Vec<Rational>),
    Nothing,
    Unknown,
}

impl Found {
    pub fn outcome(&self) -> Outcome {
        match self {
            Found::Model(_) => Outcome::Satisfiable,
            Found::Nothing => Outcome::Unsatisfiable,
            Found::Unknown => Outcome::Unknown,
        }
    }
}

pub struct Problem<'a> {
    pub whole: &'a [bool],
    pub constraints: Vec<Constraint>,
    pub apart: Vec<Linear>,
}

fn can_leave_zero(whole: &[bool], kept: &[Constraint], form: &Linear, budget: &mut Budget) -> bool {
    [form.clone(), form.negated()].into_iter().any(|side| {
        let mut constraints = kept.to_vec();
        match tightened(
            &Constraint {
                form: side,
                relation: Relation::Below,
            },
            whole,
        ) {
            Some(tight) => constraints.push(tight),
            None => return false,
        }
        model_of(whole.len(), &constraints, budget) != Some(None)
    })
}

/// A quick way to rule a branch out: equalities are solved exactly, the rest is asked with whole numbers allowed to
/// be fractions and each `apart` form looked at alone.
pub fn relaxed(problem: &Problem, budget: &mut Budget) -> Outcome {
    let reduced = match without_equalities(problem, budget.work) {
        None => return Outcome::Unknown,
        Some(None) => return Outcome::Unsatisfiable,
        Some(Some(reduced)) => reduced,
    };
    if reduced
        .apart
        .iter()
        .any(|form| form.terms.is_empty() && form.constant.is_zero())
    {
        return Outcome::Unsatisfiable;
    }
    let mut kept = Vec::new();
    for constraint in &reduced.constraints {
        match tightened(constraint, &reduced.whole) {
            Some(tight) => kept.push(tight),
            None => return Outcome::Unsatisfiable,
        }
    }
    kept.retain(|constraint| !constraint.form.terms.is_empty());
    if kept.is_empty() {
        return Outcome::Satisfiable;
    }
    let model = match model_of(reduced.whole.len(), &kept, budget) {
        None => return Outcome::Unknown,
        Some(None) => return Outcome::Unsatisfiable,
        Some(Some(model)) => model,
    };
    let bound: HashSet<usize> = kept
        .iter()
        .flat_map(|constraint| constraint.form.terms.keys().copied())
        .collect();
    let stuck = |form: &&Linear| {
        !form.terms.is_empty()
            && form.terms.keys().all(|variable| bound.contains(variable))
            && form.value_at(&model).is_zero()
    };
    for form in reduced.apart.iter().filter(stuck) {
        if !can_leave_zero(&reduced.whole, &kept, form, budget) {
            return Outcome::Unsatisfiable;
        }
    }
    Outcome::Satisfiable
}

#[cfg(test)]
mod tests;
