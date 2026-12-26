//! Whole-number sharpening: a bound on whole numbers moves to the nearest whole value that still fits.
use super::{Constraint, Linear, Relation};
use crate::solver::numbers::Rational;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Zero};

/// The form scaled so that its weights are whole numbers with no common divisor.
pub fn whole_weights(form: &Linear) -> Option<Linear> {
    let common = form
        .terms
        .values()
        .fold(BigInt::one(), |common, weight| common.lcm(weight.denominator()));
    let scaled = form.scaled(&Rational::of_integer(common));
    let divisor = scaled
        .terms
        .values()
        .fold(BigInt::zero(), |divisor, weight| divisor.gcd(weight.numerator()));
    (!divisor.is_zero()).then(|| scaled.scaled(&Rational::new(&BigInt::one(), &divisor)))
}

/// The constraint as it stands for whole numbers, or nothing when no whole numbers can meet it.
pub fn tightened(constraint: &Constraint, whole: &[bool]) -> Option<Constraint> {
    if constraint.form.terms.is_empty() {
        return constraint.holds_for_constant().then(|| constraint.clone());
    }
    if !constraint.form.terms.keys().all(|variable| whole[*variable]) {
        return Some(constraint.clone());
    }
    let Some(form) = whole_weights(&constraint.form) else {
        return Some(constraint.clone());
    };
    let limit = form.constant.neg();
    let terms = form.terms;
    let bounded = |limit: Rational| Constraint {
        form: Linear {
            terms: terms.clone(),
            constant: limit.neg(),
        },
        relation: Relation::AtMost,
    };
    match constraint.relation {
        Relation::AtMost => Some(bounded(limit.floor())),
        Relation::Below => Some(bounded(limit.ceil().sub(&Rational::one()))),
        Relation::Equal => {
            let scaled = Linear {
                terms: terms.clone(),
                constant: form.constant.clone(),
            };
            limit.is_integer().then_some(Constraint {
                form: scaled,
                relation: Relation::Equal,
            })
        }
    }
}

/// Whether whole numbers can never bring the form to zero.
pub fn never_zero(form: &Linear, whole: &[bool]) -> bool {
    if form.terms.is_empty() {
        return !form.constant.is_zero();
    }
    form.terms.keys().all(|variable| whole[*variable])
        && whole_weights(form).is_some_and(|scaled| !scaled.constant.is_integer())
}
