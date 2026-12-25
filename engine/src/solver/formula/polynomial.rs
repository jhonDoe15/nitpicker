//! Number expressions as sums of products of unknowns, one sum for each way the choices inside can fall.
use super::{Arith, Bool, Refusal};
use crate::solver::numbers::Rational;
use std::collections::BTreeMap;
use std::rc::Rc;

const MAX_CASES: usize = 256;

pub type Product = Vec<usize>;

#[derive(Clone, Debug)]
pub struct Polynomial {
    pub terms: BTreeMap<Product, Rational>,
}

impl Polynomial {
    fn of(product: Product, weight: Rational) -> Polynomial {
        Polynomial {
            terms: BTreeMap::from([(product, weight)]),
        }
        .cleaned()
    }

    fn cleaned(mut self) -> Polynomial {
        self.terms.retain(|_, weight| !weight.is_zero());
        self
    }

    pub fn plus(&self, other: &Polynomial) -> Polynomial {
        let mut terms = self.terms.clone();
        for (product, weight) in &other.terms {
            let sum = terms
                .get(product)
                .map_or_else(|| weight.clone(), |known| known.add(weight));
            terms.insert(product.clone(), sum);
        }
        Polynomial { terms }.cleaned()
    }

    pub fn negated(&self) -> Polynomial {
        Polynomial {
            terms: self
                .terms
                .iter()
                .map(|(product, weight)| (product.clone(), weight.neg()))
                .collect(),
        }
    }

    pub fn minus(&self, other: &Polynomial) -> Polynomial {
        self.plus(&other.negated())
    }

    fn times(&self, other: &Polynomial) -> Polynomial {
        let mut result = Polynomial { terms: BTreeMap::new() };
        for (first, weight) in &self.terms {
            for (second, factor) in &other.terms {
                let mut product: Product = first.iter().chain(second).copied().collect();
                product.sort_unstable();
                result = result.plus(&Polynomial::of(product, weight.mul(factor)));
            }
        }
        result
    }
}

pub type Guard = (Rc<Bool>, bool);

pub struct Case {
    pub guards: Vec<Guard>,
    pub value: Polynomial,
}

fn guarded(guard: Guard, cases: Vec<Case>) -> impl Iterator<Item = Case> {
    cases.into_iter().map(move |case| Case {
        guards: std::iter::once(guard.clone()).chain(case.guards).collect(),
        value: case.value,
    })
}

fn paired(
    left: &Rc<Arith>,
    right: &Rc<Arith>,
    join: fn(&Polynomial, &Polynomial) -> Polynomial,
) -> Result<Vec<Case>, Refusal> {
    let firsts = cases(left)?;
    let seconds = cases(right)?;
    if firsts.len() * seconds.len() > MAX_CASES {
        return Err(Refusal::TooManyCases);
    }
    let mut joined = Vec::new();
    for first in &firsts {
        for second in &seconds {
            joined.push(Case {
                guards: first.guards.iter().chain(&second.guards).cloned().collect(),
                value: join(&first.value, &second.value),
            });
        }
    }
    Ok(joined)
}

/// Every way the choices inside the expression can fall, each with the conditions that pick it.
pub fn cases(arith: &Rc<Arith>) -> Result<Vec<Case>, Refusal> {
    let single = |value: Polynomial| {
        Ok(vec![Case {
            guards: Vec::new(),
            value,
        }])
    };
    match arith.as_ref() {
        Arith::Constant(value) => single(Polynomial::of(Vec::new(), value.clone())),
        Arith::Unknown(unknown) => single(Polynomial::of(vec![*unknown], Rational::one())),
        Arith::Negated(operand) => Ok(cases(operand)?
            .into_iter()
            .map(|case| Case {
                guards: case.guards,
                value: case.value.negated(),
            })
            .collect()),
        Arith::Sum(left, right) => paired(left, right, Polynomial::plus),
        Arith::Difference(left, right) => paired(left, right, Polynomial::minus),
        Arith::Product(left, right) => paired(left, right, Polynomial::times),
        Arith::Choice(test, when_true, when_false) => {
            let chosen: Vec<Case> = guarded((test.clone(), true), cases(when_true)?)
                .chain(guarded((test.clone(), false), cases(when_false)?))
                .collect();
            if chosen.len() > MAX_CASES {
                Err(Refusal::TooManyCases)
            } else {
                Ok(chosen)
            }
        }
    }
}
