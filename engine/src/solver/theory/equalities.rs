//! Equalities are solved before the search for numbers: each one removes an unknown, and equalities between whole
//! numbers are solved the way Euclid finds a common divisor, so `2 * a = 2 * b + 1` is seen to have no answer.
use super::integers::whole_weights;
use super::{Constraint, Linear, Problem, Relation};
use crate::solver::Work;
use crate::solver::numbers::Rational;
use num_integer::Integer;
use num_traits::Signed;

pub struct Reduced {
    pub whole: Vec<bool>,
    pub constraints: Vec<Constraint>,
    pub apart: Vec<Linear>,
    solved: Vec<(usize, Linear)>,
}

fn substituted(form: &Linear, unknown: usize, value: &Linear) -> Linear {
    let Some(weight) = form.terms.get(&unknown) else {
        return form.clone();
    };
    let mut result = Linear {
        terms: form.terms.clone(),
        constant: form.constant.add(&value.constant.mul(weight)),
    };
    result.terms.remove(&unknown);
    for (other, factor) in &value.terms {
        let total = result
            .terms
            .get(other)
            .map_or_else(|| factor.mul(weight), |known| known.add(&factor.mul(weight)));
        if total.is_zero() {
            result.terms.remove(other);
        } else {
            result.terms.insert(*other, total);
        }
    }
    result
}

/// `unknown` written with the other unknowns of `form = 0`.
fn solved_for(form: &Linear, unknown: usize) -> Linear {
    let weight = form.terms[&unknown].clone();
    let mut rest = Linear {
        terms: form.terms.clone(),
        constant: form.constant.clone(),
    };
    rest.terms.remove(&unknown);
    rest.scaled(&Rational::one().div(&weight).neg())
}

impl Reduced {
    fn terms(&self) -> usize {
        let kept = self.constraints.iter().map(|constraint| &constraint.form);
        kept.chain(&self.apart).map(|form| form.terms.len() + 1).sum()
    }

    fn replace(&mut self, equalities: &mut [Linear], unknown: usize, value: Linear) {
        for form in equalities.iter_mut().chain(self.apart.iter_mut()) {
            *form = substituted(form, unknown, &value);
        }
        for constraint in &mut self.constraints {
            constraint.form = substituted(&constraint.form, unknown, &value);
        }
        self.solved.push((unknown, value));
    }

    /// One step on a whole-number equality: solve it when a weight is one, else shrink its weights.
    fn whole_step(&mut self, equalities: &mut [Linear], form: &Linear) -> bool {
        let Some(scaled) = whole_weights(form).filter(|scaled| scaled.constant.is_integer()) else {
            return false;
        };
        let lightest = scaled.terms.iter().min_by_key(|(_, weight)| weight.numerator().abs());
        let (smallest, weight) = lightest
            .map(|(unknown, weight)| (*unknown, weight.clone()))
            .expect("the form has unknowns");
        if weight.numerator().abs() == num_bigint::BigInt::from(1) {
            self.replace(equalities, smallest, solved_for(&scaled, smallest));
            return true;
        }
        self.whole.push(true);
        let mut value = Linear::of_variable(self.whole.len() - 1);
        for (other, factor) in scaled.terms.iter().filter(|(other, _)| **other != smallest) {
            let quotient = factor.numerator().div_floor(weight.numerator());
            value.terms.insert(*other, Rational::of_integer(-quotient));
        }
        value.terms.retain(|_, factor| !factor.is_zero());
        self.replace(equalities, smallest, value);
        true
    }

    /// The numbers of the unknowns that were solved away, from the numbers of the ones that were kept.
    pub fn completed(&self, mut model: Vec<Rational>) -> Vec<Rational> {
        for (unknown, value) in self.solved.iter().rev() {
            model[*unknown] = value.value_at(&model);
        }
        model
    }
}

/// The problem without its equalities (`Some(Some)`), proof that the equalities alone have no answer (`Some(None)`), or
/// nothing when the work ran out.
pub fn without_equalities(problem: &Problem, work: &Work) -> Option<Option<Reduced>> {
    let Problem {
        whole,
        constraints,
        apart,
    } = problem;
    let (equal, other): (Vec<Constraint>, Vec<Constraint>) = constraints
        .iter()
        .cloned()
        .partition(|constraint| constraint.relation == Relation::Equal);
    let mut equalities: Vec<Linear> = equal.into_iter().map(|constraint| constraint.form).collect();
    let mut reduced = Reduced {
        whole: whole.to_vec(),
        constraints: other,
        apart: apart.clone(),
        solved: Vec::new(),
    };
    let mut next = 0;
    while next < equalities.len() {
        let form = equalities[next].clone();
        work.charge_terms(reduced.terms() + equalities.len());
        if work.is_spent() {
            return None;
        }
        if form.terms.is_empty() {
            if !form.constant.is_zero() {
                return Some(None);
            }
            next += 1;
        } else if let Some(real) = form.terms.keys().copied().find(|unknown| !reduced.whole[*unknown]) {
            reduced.replace(&mut equalities, real, solved_for(&form, real));
        } else if !reduced.whole_step(&mut equalities, &form) {
            return Some(None);
        }
    }
    Some(Some(reduced))
}
