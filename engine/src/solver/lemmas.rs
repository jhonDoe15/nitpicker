//! What is added to a question when the numbers found for a product are not the product of its factors.
use super::formula::lower::{Definition, Lowering, Nnf};
use super::numbers::Rational;
use super::theory::{Constraint, Relation};
use std::collections::{HashMap, HashSet};

pub type Seen = HashSet<(Definition, Rational, Rational)>;

fn tangents(
    lowering: &mut Lowering,
    definition: Definition,
    point: &(Rational, Rational),
    seen: &mut Seen,
) -> Vec<Nnf> {
    if seen.insert((definition, point.0.clone(), point.1.clone())) {
        lowering.tangent_lemmas(definition, &point.0, &point.1)
    } else {
        Vec::new()
    }
}

/// Equal factors make equal products, said of the products for which the numbers just found break it.
pub fn agreeing(lowering: &mut Lowering, model: &[Rational]) -> Vec<Nnf> {
    let mut first_of = HashMap::new();
    let mut lemmas = Vec::new();
    for definition in lowering.definitions.clone() {
        let (left, right) = (&model[definition.left], &model[definition.right]);
        let factors = if right < left { (right, left) } else { (left, right) };
        let first: Definition = *first_of.entry(factors).or_insert(definition);
        if model[first.product] != model[definition.product] {
            lemmas.extend(lowering.agreement_lemmas(first, definition));
        }
    }
    lemmas
}

/// What every product obeys whatever the numbers: its sign, and for whole factors that it is at least as far from zero.
pub fn standing(lowering: &mut Lowering, seen: &mut Seen) -> Vec<Nnf> {
    let mut lemmas = Vec::new();
    for definition in lowering.definitions.clone() {
        lemmas.extend(lowering.sign_lemmas(definition));
        if lowering.whole[definition.left] && lowering.whole[definition.right] {
            let (zero, one) = (Rational::zero(), Rational::one());
            for point in [
                (zero.clone(), one.clone()),
                (zero.clone(), one.neg()),
                (one.clone(), zero.clone()),
                (one.neg(), zero),
            ] {
                lemmas.extend(tangents(lowering, definition, &point, seen));
            }
        }
    }
    lemmas
}

/// The least and most that the constraints on one unknown alone allow it, where they say.
fn box_of(constraints: &[Constraint], unknown: usize) -> [Option<Rational>; 2] {
    let mut found: [Option<Rational>; 2] = [None, None];
    for constraint in constraints.iter().filter(|constraint| constraint.form.terms.len() == 1) {
        let Some(weight) = constraint.form.terms.get(&unknown) else {
            continue;
        };
        let limit = constraint.form.constant.neg().div(weight);
        let equal = constraint.relation == Relation::Equal;
        if equal || weight.is_negative() {
            found[0] = Some(
                found[0]
                    .take()
                    .map_or(limit.clone(), |least| if least < limit { limit.clone() } else { least }),
            );
        }
        if equal || weight.is_positive() {
            found[1] = Some(
                found[1]
                    .take()
                    .map_or(limit.clone(), |most| if limit < most { limit.clone() } else { most }),
            );
        }
    }
    found
}

/// The planes through the corners of the box the factors are held in: a product of two bounded factors lies
/// between them, which no single point's planes say.
fn cornered(lowering: &mut Lowering, definition: Definition, constraints: &[Constraint], seen: &mut Seen) -> Vec<Nnf> {
    let (left, right) = (
        box_of(constraints, definition.left),
        box_of(constraints, definition.right),
    );
    let mut lemmas = Vec::new();
    for first in left.iter().flatten() {
        for second in right.iter().flatten() {
            lemmas.extend(tangents(lowering, definition, &(first.clone(), second.clone()), seen));
        }
    }
    lemmas
}

/// What rules out the numbers just found for a product that is not the product of its factors.
pub fn refined(
    lowering: &mut Lowering,
    definition: Definition,
    model: &[Rational],
    constraints: &[Constraint],
    seen: &mut Seen,
) -> Vec<Nnf> {
    let mut lemmas = cornered(lowering, definition, constraints, seen);
    for (factor, other) in [(definition.left, definition.right), (definition.right, definition.left)] {
        if lowering.whole[factor] && model[factor].is_integer() {
            lemmas.push(lowering.value_lemma(definition.product, factor, other, &model[factor]));
        }
    }
    lemmas.extend(tangents(
        lowering,
        definition,
        &(model[definition.left].clone(), model[definition.right].clone()),
        seen,
    ));
    lemmas
}
