//! The full answer for one set of facts: equalities solved, whole numbers split until they are whole, and each
//! `apart` form split to one side of zero. Forms that read an unknown no bound mentions are left for the end, where
//! that unknown simply steps aside.
use super::equalities::without_equalities;
use super::{Constraint, Found, Linear, Problem, Relation, model_of, never_zero, tightened};
use crate::solver::Budget;
use crate::solver::numbers::Rational;
use std::collections::{BTreeMap, HashSet};

const MAX_SPLITS: usize = 48;

fn either(first: Found, second: impl FnOnce() -> Found) -> Found {
    if matches!(first, Found::Model(_)) {
        return first;
    }
    match (first, second()) {
        (_, Found::Model(model)) => Found::Model(model),
        (Found::Nothing, Found::Nothing) => Found::Nothing,
        _ => Found::Unknown,
    }
}

struct Split<'a> {
    whole: &'a [bool],
    constraints: Vec<Constraint>,
    apart: &'a [Linear],
    depth: usize,
}

impl Split<'_> {
    fn with(&self, added: Constraint, budget: &mut Budget) -> Found {
        let mut constraints = self.constraints.clone();
        constraints.push(added);
        Split {
            whole: self.whole,
            constraints,
            apart: self.apart,
            depth: self.depth + 1,
        }
        .found(budget)
    }

    fn fraction(&self, model: &[Rational], budget: &mut Budget) -> Option<Found> {
        let variable = (0..model.len()).find(|variable| self.whole[*variable] && !model[*variable].is_integer())?;
        let own = Linear::of_variable(variable);
        let below = Constraint {
            form: own.plus_constant(&model[variable].floor().neg()),
            relation: Relation::AtMost,
        };
        let above = Constraint {
            form: own.negated().plus_constant(&model[variable].ceil()),
            relation: Relation::AtMost,
        };
        Some(either(self.with(below, budget), || self.with(above, budget)))
    }

    fn zero(&self, model: &[Rational], budget: &mut Budget) -> Option<Found> {
        let form = self.apart.iter().find(|form| form.value_at(model).is_zero())?;
        let below = Constraint {
            form: form.clone(),
            relation: Relation::Below,
        };
        let above = Constraint {
            form: form.negated(),
            relation: Relation::Below,
        };
        Some(either(self.with(below, budget), || self.with(above, budget)))
    }

    fn found(&self, budget: &mut Budget) -> Found {
        let forms = self
            .constraints
            .iter()
            .map(|constraint| &constraint.form)
            .chain(self.apart);
        budget.work.charge_terms(forms.map(|form| form.terms.len() + 1).sum());
        if self.depth > MAX_SPLITS || !budget.spend() {
            return Found::Unknown;
        }
        let mut kept = Vec::new();
        for constraint in &self.constraints {
            match tightened(constraint, self.whole) {
                Some(tight) => kept.push(tight),
                None => return Found::Nothing,
            }
        }
        let Some(found) = model_of(self.whole.len(), &kept, budget) else {
            return Found::Unknown;
        };
        let Some(model) = found else { return Found::Nothing };
        let tight = Split {
            whole: self.whole,
            constraints: kept,
            apart: self.apart,
            depth: self.depth,
        };
        tight
            .fraction(&model, budget)
            .or_else(|| tight.zero(&model, budget))
            .unwrap_or(Found::Model(model))
    }
}

/// Gives every unknown that no bound mentions a whole number that keeps the forms reading it away from zero.
fn stepped_aside(mut model: Vec<Rational>, loose: &[Linear], bound: &HashSet<usize>) -> Vec<Rational> {
    let last_free = |form: &Linear| {
        form.terms
            .keys()
            .rev()
            .copied()
            .find(|unknown| !bound.contains(unknown))
    };
    let mut reading: BTreeMap<usize, Vec<&Linear>> = BTreeMap::new();
    for form in loose {
        if let Some(unknown) = last_free(form) {
            reading.entry(unknown).or_default().push(form);
        }
    }
    for (unknown, forms) in reading {
        let taken: HashSet<Rational> = forms
            .into_iter()
            .map(|form| {
                model[unknown] = Rational::zero();
                form.value_at(&model).div(&form.terms[&unknown]).neg()
            })
            .collect();
        let mut choice = Rational::zero();
        while taken.contains(&choice) {
            choice = choice.add(&Rational::one());
        }
        model[unknown] = choice;
    }
    model
}

/// Numbers that meet every constraint, keep every `apart` form away from zero and are whole where asked.
pub fn feasible(problem: &Problem, budget: &mut Budget) -> Found {
    let reduced = match without_equalities(problem, budget.work) {
        None => return Found::Unknown,
        Some(None) => return Found::Nothing,
        Some(Some(reduced)) => reduced,
    };
    let apart: Vec<Linear> = reduced
        .apart
        .iter()
        .filter(|form| !never_zero(form, &reduced.whole))
        .cloned()
        .collect();
    if apart.iter().any(|form| form.terms.is_empty()) {
        return Found::Nothing;
    }
    let bound: HashSet<usize> = reduced
        .constraints
        .iter()
        .flat_map(|constraint| constraint.form.terms.keys().copied())
        .collect();
    let (tied, loose): (Vec<Linear>, Vec<Linear>) = apart
        .into_iter()
        .partition(|form| form.terms.keys().all(|unknown| bound.contains(unknown)));
    match (Split {
        whole: &reduced.whole,
        constraints: reduced.constraints.clone(),
        apart: &tied,
        depth: 0,
    })
    .found(budget)
    {
        Found::Model(model) => {
            Found::Model(reduced.completed(stepped_aside(model, &loose, &bound))[..problem.whole.len()].to_vec())
        }
        other => other,
    }
}
