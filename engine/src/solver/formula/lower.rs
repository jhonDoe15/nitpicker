//! From a formula to and/or over plain facts: yes/no unknowns and sums compared with zero.
use super::polynomial::{Polynomial, Product, cases};
use super::{Arith, Bool, Compare, Refusal};
use crate::solver::Work;
use crate::solver::numbers::Rational;
use crate::solver::theory::{Constraint, Linear, Relation};
use std::collections::HashMap;
use std::rc::Rc;

/// Reading one comparison takes about as long as handling this many terms of a sum.
const TERMS_PER_COMPARISON: usize = 96;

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

pub struct Lowering<'a> {
    work: &'a Work,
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
    let mut kept: Vec<Nnf> = parts
        .into_iter()
        .filter(|part| !matches!(part, Nnf::Constant(true)))
        .collect();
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
    let mut kept: Vec<Nnf> = parts
        .into_iter()
        .filter(|part| !matches!(part, Nnf::Constant(false)))
        .collect();
    match kept.len() {
        0 => Nnf::Constant(false),
        1 => kept.remove(0),
        _ => Nnf::Any(kept),
    }
}

impl Lowering<'_> {
    pub fn new<'a>(whole: &[bool], work: &'a Work) -> Lowering<'a> {
        Lowering {
            work,
            atoms: Vec::new(),
            index: HashMap::new(),
            products: HashMap::new(),
            definitions: Vec::new(),
            whole: whole.to_vec(),
        }
    }

    pub fn flag_atom(&self, flag: usize) -> Option<usize> {
        self.index.get(&Atom::Flag(flag)).copied()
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
        self.definitions.push(Definition {
            product: made,
            left,
            right: *right,
        });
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
        let size = if leading.is_negative() {
            leading.neg()
        } else {
            leading.clone()
        };
        let scaled = form.scaled(&Rational::one().div(&size));
        if leading.is_positive() || relation == Relation::Equal {
            let oriented = if leading.is_positive() {
                scaled
            } else {
                scaled.negated()
            };
            return self.fact(
                Atom::Related(Constraint {
                    form: oriented,
                    relation,
                }),
                holds,
            );
        }
        let flipped = if relation == Relation::Below {
            Relation::AtMost
        } else {
            Relation::Below
        };
        self.fact(
            Atom::Related(Constraint {
                form: scaled.negated(),
                relation: flipped,
            }),
            !holds,
        )
    }

    fn is_whole(&self, arith: &Arith) -> bool {
        match arith {
            Arith::Constant(value) => value.is_integer(),
            Arith::Unknown(unknown) => self.whole[*unknown],
            Arith::Negated(operand) => self.is_whole(operand),
            Arith::Sum(left, right)
            | Arith::Difference(left, right)
            | Arith::Product(left, right)
            | Arith::Choice(_, left, right) => self.is_whole(left) && self.is_whole(right),
        }
    }

    /// `arith` with each outermost choice named as a new unknown, and for each the fact that it takes the chosen value.
    fn named_choices(&mut self, arith: &Rc<Arith>, named: &mut Vec<Nnf>) -> Result<Rc<Arith>, Refusal> {
        Ok(match arith.as_ref() {
            Arith::Constant(_) | Arith::Unknown(_) => arith.clone(),
            Arith::Negated(operand) => Rc::new(Arith::Negated(self.named_choices(operand, named)?)),
            Arith::Sum(left, right) => Rc::new(Arith::Sum(
                self.named_choices(left, named)?,
                self.named_choices(right, named)?,
            )),
            Arith::Difference(left, right) => Rc::new(Arith::Difference(
                self.named_choices(left, named)?,
                self.named_choices(right, named)?,
            )),
            Arith::Product(left, right) => Rc::new(Arith::Product(
                self.named_choices(left, named)?,
                self.named_choices(right, named)?,
            )),
            Arith::Choice(test, when_true, when_false) => {
                self.whole.push(self.is_whole(when_true) && self.is_whole(when_false));
                let unknown = Rc::new(Arith::Unknown(self.whole.len() - 1));
                let first = all(vec![
                    self.lowered(test, true)?,
                    self.compared(Compare::Equal, &unknown, when_true, true)?,
                ]);
                let second = all(vec![
                    self.lowered(test, false)?,
                    self.compared(Compare::Equal, &unknown, when_false, true)?,
                ]);
                named.push(any(vec![first, second]));
                if let (Arith::Constant(one), Arith::Constant(other)) = (when_true.as_ref(), when_false.as_ref()) {
                    let (least, most) = if one.sub(other).is_negative() {
                        (one, other)
                    } else {
                        (other, one)
                    };
                    let floor = Rc::new(Arith::Constant(least.clone()));
                    let ceiling = Rc::new(Arith::Constant(most.clone()));
                    named.push(self.compared(Compare::AtMost, &floor, &unknown, true)?);
                    named.push(self.compared(Compare::AtMost, &unknown, &ceiling, true)?);
                }
                unknown
            }
        })
    }

    /// The comparison with its choices named, for one with too many ways the choices can fall to read each way.
    fn compared_by_name(&mut self, compare: Compare, difference: &Rc<Arith>, holds: bool) -> Result<Nnf, Refusal> {
        let mut parts = Vec::new();
        let plain = self.named_choices(difference, &mut parts)?;
        let [case] = cases(&plain)?.try_into().map_err(|_| Refusal::TooManyCases)?;
        parts.push(self.related(compare, &case.value, holds));
        Ok(all(parts))
    }

    fn compared(&mut self, compare: Compare, left: &Rc<Arith>, right: &Rc<Arith>, holds: bool) -> Result<Nnf, Refusal> {
        self.work.charge_terms(TERMS_PER_COMPARISON);
        let difference = Rc::new(Arith::Difference(left.clone(), right.clone()));
        let every = match cases(&difference) {
            Err(Refusal::TooManyCases) => return self.compared_by_name(compare, &difference, holds),
            other => other?,
        };
        let mut ways = Vec::new();
        for case in every {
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
        self.work.charge_terms(1);
        if self.work.is_spent() {
            return Err(Refusal::TooMuchWork);
        }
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
