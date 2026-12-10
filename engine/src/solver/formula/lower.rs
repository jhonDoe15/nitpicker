//! From a formula to and/or over plain facts: yes/no unknowns and sums compared with zero.
use super::polynomial::{cases, Polynomial, Product};
use super::{Arith, Bool, Compare, Refusal};
use crate::solver::numbers::Rational;
use crate::solver::theory::{Constraint, Linear, Relation};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum Nnf {
    Constant(bool),
    Fact(usize, bool),
    All(Vec<Nnf>),
    Any(Vec<Nnf>),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Atom {
    Flag(usize),
    Related(Constraint),
}

pub struct Lowering {
    pub atoms: Vec<Atom>,
    index: HashMap<Atom, usize>,
    products: HashMap<Product, usize>,
    pub definitions: Vec<Definition>,
    pub whole: Vec<bool>,
}

/// `product` stands for `left * right`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Definition {
    pub product: usize,
    pub left: usize,
    pub right: usize,
}

pub fn all(parts: Vec<Nnf>) -> Nnf {
    if parts.iter().any(|part| matches!(part, Nnf::Constant(false))) {
        return Nnf::Constant(false);
    }
    let mut kept: Vec<Nnf> = parts.into_iter().filter(|part| !matches!(part, Nnf::Constant(true))).collect();
    match kept.len() {
        0 => Nnf::Constant(true),
        1 => kept.remove(0),
        _ => Nnf::All(kept),
    }
}

pub fn any(parts: Vec<Nnf>) -> Nnf {
    if parts.iter().any(|part| matches!(part, Nnf::Constant(true))) {
        return Nnf::Constant(true);
    }
    let mut kept: Vec<Nnf> = parts.into_iter().filter(|part| !matches!(part, Nnf::Constant(false))).collect();
    match kept.len() {
        0 => Nnf::Constant(false),
        1 => kept.remove(0),
        _ => Nnf::Any(kept),
    }
}

impl Lowering {
    pub fn new(whole: &[bool]) -> Lowering {
        Lowering { atoms: Vec::new(), index: HashMap::new(), products: HashMap::new(), definitions: Vec::new(), whole: whole.to_vec() }
    }

    fn fact(&mut self, atom: Atom, holds: bool) -> Nnf {
        let next = self.atoms.len();
        let found = *self.index.entry(atom.clone()).or_insert(next);
        if found == next {
            self.atoms.push(atom);
        }
        Nnf::Fact(found, holds)
    }

    fn unknown_of(&mut self, product: &Product) -> usize {
        if let [single] = product.as_slice() {
            return *single;
        }
        if let Some(found) = self.products.get(product) {
            return *found;
        }
        let (right, rest) = product.split_last().expect("a product has factors");
        let left = self.unknown_of(&rest.to_vec());
        self.whole.push(self.whole[left] && self.whole[*right]);
        let made = self.whole.len() - 1;
        self.products.insert(product.clone(), made);
        self.definitions.push(Definition { product: made, left, right: *right });
        made
    }

    fn linear(&mut self, polynomial: &Polynomial) -> Linear {
        let mut form = Linear::default();
        for (product, weight) in &polynomial.terms {
            if product.is_empty() {
                form.constant = weight.clone();
            } else {
                form.terms.insert(self.unknown_of(product), weight.clone());
            }
        }
        form
    }

    fn related(&mut self, compare: Compare, difference: &Polynomial, holds: bool) -> Nnf {
        let form = self.linear(difference);
        let relation = match compare {
            Compare::Below => Relation::Below,
            Compare::AtMost => Relation::AtMost,
            Compare::Equal => Relation::Equal,
        };
        self.bound(form, relation, holds)
    }

    /// `form relation 0`, or its negation, as one fact.
    pub fn bound(&mut self, form: Linear, relation: Relation, holds: bool) -> Nnf {
        let Some(leading) = form.terms.values().next().cloned() else {
            return Nnf::Constant(Constraint { form, relation }.holds_for_constant() == holds);
        };
        let size = if leading.is_negative() { leading.neg() } else { leading.clone() };
        let scaled = form.scaled(&Rational::one().div(&size));
        if leading.is_positive() || relation == Relation::Equal {
            let oriented = if leading.is_positive() { scaled } else { scaled.negated() };
            return self.fact(Atom::Related(Constraint { form: oriented, relation }), holds);
        }
        let flipped = if relation == Relation::Below { Relation::AtMost } else { Relation::Below };
        self.fact(Atom::Related(Constraint { form: scaled.negated(), relation: flipped }), !holds)
    }

    fn compared(&mut self, compare: Compare, left: &Rc<Arith>, right: &Rc<Arith>, holds: bool) -> Result<Nnf, Refusal> {
        let difference = Rc::new(Arith::Difference(left.clone(), right.clone()));
        let mut ways = Vec::new();
        for case in cases(&difference)? {
            let mut parts = Vec::new();
            for (guard, expected) in &case.guards {
                parts.push(self.lowered(guard, *expected)?);
            }
            parts.push(self.related(compare, &case.value, holds));
            ways.push(all(parts));
        }
        Ok(any(ways))
    }

    fn each(&mut self, parts: &[Rc<Bool>], holds: bool) -> Result<Vec<Nnf>, Refusal> {
        parts.iter().map(|part| self.lowered(part, holds)).collect()
    }

    /// The formula, or its negation when `holds` is false, with negations pushed down to the facts.
    pub fn lowered(&mut self, formula: &Rc<Bool>, holds: bool) -> Result<Nnf, Refusal> {
        Ok(match formula.as_ref() {
            Bool::Constant(value) => Nnf::Constant(*value == holds),
            Bool::Flag(flag) => self.fact(Atom::Flag(*flag), holds),
            Bool::Not(operand) => self.lowered(operand, !holds)?,
            Bool::All(parts) if holds => all(self.each(parts, true)?),
            Bool::All(parts) => any(self.each(parts, false)?),
            Bool::Any(parts) if holds => any(self.each(parts, true)?),
            Bool::Any(parts) => all(self.each(parts, false)?),
            Bool::Choice(test, when_true, when_false) => {
                let first = all(vec![self.lowered(test, true)?, self.lowered(when_true, holds)?]);
                let second = all(vec![self.lowered(test, false)?, self.lowered(when_false, holds)?]);
                any(vec![first, second])
            }
            Bool::Compared(compare, left, right) => self.compared(*compare, left, right, holds)?,
        })
    }
}
