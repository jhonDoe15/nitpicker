//! Number and yes/no expressions as circuits. A number keeps only as many bits as the numbers it can be need, or as
//! are read of it, and an unknown that a fixed-width operation added is wired to the value it comes from.
use super::gates::{Bits, Gates, extended, written};
use super::limits::{Limits, Source, from_zero, needed};
use super::sat::{FALSE, Lit, TRUE};
use crate::solver::formula::encode::Encoding;
use crate::solver::formula::{Arith, Bool, Compare};
use num_bigint::BigInt;
use num_traits::Signed;
use std::collections::HashMap;
use std::rc::Rc;

/// How many bits lie between the numbers two texts are given.
const BETWEEN_TEXTS: usize = 8;

pub struct Circuit<'a> {
    pub gates: Gates,
    pub(super) encoding: &'a Encoding,
    pub(super) sources: HashMap<usize, Source>,
    pub(super) limits: HashMap<*const Arith, Limits>,
    pub(super) unknown_limits: HashMap<usize, Limits>,
    numbers: HashMap<*const Arith, Bits>,
    pub free: HashMap<usize, Bits>,
    truths: HashMap<*const Bool, Lit>,
    pub flags: HashMap<usize, Lit>,
    pub(super) reach: Option<usize>,
    /// An unknown without limits of its own was held between limits, so "cannot hold" is no proof.
    pub is_narrowed: bool,
}

impl<'a> Circuit<'a> {
    /// `reach`: how many bits an unknown without limits may have. Without it a comparison that reads such an unknown, or
    /// a number that is not whole, may turn out either way, so "cannot hold" is a proof and "can hold" is none.
    pub fn new(encoding: &'a Encoding, reach: Option<usize>) -> Circuit<'a> {
        let mut circuit = Circuit {
            gates: Gates::new(),
            encoding,
            sources: HashMap::new(),
            limits: HashMap::new(),
            unknown_limits: HashMap::new(),
            numbers: HashMap::new(),
            free: HashMap::new(),
            truths: HashMap::new(),
            flags: HashMap::new(),
            reach,
            is_narrowed: false,
        };
        for (unknown, width) in encoding.vectors.values() {
            circuit.sources.insert(*unknown, Source::Free(width.range()));
        }
        circuit
    }

    /// Gives every text its own number, far enough apart for others to lie between them. Texts are free otherwise, and
    /// telling many of them apart bit by bit is most of the work of a question that has many.
    pub fn with_numbered_texts(mut self) -> Circuit<'a> {
        for (index, unknown) in self.encoding.literal_unknowns().enumerate() {
            let number = BigInt::from(index + 1) << BETWEEN_TEXTS;
            self.sources.insert(unknown, Source::Free((number.clone(), number)));
            self.is_narrowed = true;
        }
        self
    }

    /// The low `width` bits of an expression, or fewer when the last of them is its sign already.
    fn number(&mut self, arith: &Rc<Arith>, width: usize) -> Option<Bits> {
        let width = width.min(needed(&self.limits_of(arith)?));
        if let Some(known) = self
            .numbers
            .get(&Rc::as_ptr(arith))
            .filter(|known| known.len() >= width)
        {
            return Some(known[..width].to_vec());
        }
        let bits = match arith.as_ref() {
            Arith::Constant(value) => written(value.numerator(), width),
            Arith::Unknown(unknown) => self.unknown(*unknown, width)?,
            Arith::Negated(operand) => {
                let bits = self.number(operand, width)?;
                self.gates.difference(&[FALSE], &bits, width)
            }
            Arith::Sum(left, right) => {
                let (first, second) = (self.number(left, width)?, self.number(right, width)?);
                self.gates.sum(&first, &second, FALSE, width)
            }
            Arith::Difference(left, right) => {
                let (first, second) = (self.number(left, width)?, self.number(right, width)?);
                self.gates.difference(&first, &second, width)
            }
            Arith::Product(left, right) => self.product(left, right, width)?,
            Arith::Choice(test, when_true, when_false) => {
                let test = self.truth(test)?;
                let (first, second) = (self.number(when_true, width)?, self.number(when_false, width)?);
                let (first, second) = (extended(&first, width), extended(&second, width));
                first
                    .iter()
                    .zip(&second)
                    .map(|(one, other)| self.gates.choice(test, *one, *other))
                    .collect()
            }
        };
        self.numbers.insert(Rc::as_ptr(arith), bits.clone());
        Some(bits)
    }

    fn product(&mut self, left: &Rc<Arith>, right: &Rc<Arith>, width: usize) -> Option<Bits> {
        let known = |arith: &Arith| matches!(arith, Arith::Constant(_));
        let shorter = needed(&self.limits_of(left)?) <= needed(&self.limits_of(right)?);
        let (by, value) = if known(left) || (shorter && !known(right)) {
            (left, right)
        } else {
            (right, left)
        };
        let bits = self.number(value, width)?;
        if let Arith::Constant(factor) = by.as_ref() {
            let size = factor.numerator().abs();
            let made = self
                .gates
                .product(&written(&size, needed(&from_zero(size.clone()))), &bits, width);
            return Some(if factor.is_negative() {
                self.gates.difference(&[FALSE], &made, width)
            } else {
                made
            });
        }
        let mut times = self.number(by, width)?;
        if needed(&self.limits_of(by)?) > width {
            times.push(FALSE);
        }
        Some(self.gates.product(&times, &bits, width))
    }

    fn unknown(&mut self, unknown: usize, width: usize) -> Option<Bits> {
        self.unknown_limits(unknown)?;
        Some(match self.sources.get(&unknown).cloned()? {
            Source::Free(limits) => {
                if !self.free.contains_key(&unknown) {
                    let bits = self.gates.between(&limits.0, &limits.1, needed(&limits));
                    self.free.insert(unknown, bits);
                }
                self.free.get(&unknown)?[..width].to_vec()
            }
            Source::Low { value, bits, signed } => {
                let mut kept = extended(&self.number(&value, bits)?, bits);
                if !signed {
                    kept.push(FALSE);
                }
                extended(&kept, width)
            }
            Source::High { value, dropped } => {
                let bits = extended(&self.number(&value, width + dropped)?, width + dropped);
                bits[dropped..].to_vec()
            }
            Source::Bit { value, place } => {
                let bits = extended(&self.number(&value, place + 1)?, place + 1);
                extended(&[bits[place], FALSE], width)
            }
            Source::Both(one, other) => {
                let (first, second) = (self.number(&one, 1)?, self.number(&other, 1)?);
                extended(&[self.gates.and(first[0], second[0]), FALSE], width)
            }
        })
    }

    fn compared(&mut self, compare: Compare, left: &Rc<Arith>, right: &Rc<Arith>) -> Option<Lit> {
        let (first, second) = (self.limits_of(left)?, self.limits_of(right)?);
        let (always, never) = match compare {
            Compare::Below => (first.1 < second.0, first.0 >= second.1),
            Compare::AtMost => (first.1 <= second.0, first.0 > second.1),
            Compare::Equal => (false, first.1 < second.0 || second.1 < first.0),
        };
        if always || never {
            return Some(TRUE.given(always));
        }
        let (first, second) = (self.number(left, needed(&first))?, self.number(right, needed(&second))?);
        Some(match compare {
            Compare::Below => self.gates.below(&first, &second),
            Compare::AtMost => !self.gates.below(&second, &first),
            Compare::Equal => self.gates.equal(&first, &second),
        })
    }

    /// The literal that holds exactly when the formula does; nothing when a number in it is not whole.
    pub fn truth(&mut self, formula: &Rc<Bool>) -> Option<Lit> {
        if let Some(known) = self.truths.get(&Rc::as_ptr(formula)) {
            return Some(*known);
        }
        let each = |circuit: &mut Circuit, parts: &[Rc<Bool>]| -> Option<Vec<Lit>> {
            parts.iter().map(|part| circuit.truth(part)).collect()
        };
        let made = match formula.as_ref() {
            Bool::Constant(value) => TRUE.given(*value),
            Bool::Flag(flag) => {
                let gates = &mut self.gates;
                *self.flags.entry(*flag).or_insert_with(|| gates.sat.variable())
            }
            Bool::Not(operand) => !self.truth(operand)?,
            Bool::All(parts) => {
                let parts = each(self, parts)?;
                self.gates.all(&parts)
            }
            Bool::Any(parts) => {
                let parts: Vec<Lit> = each(self, parts)?.into_iter().map(|part| !part).collect();
                !self.gates.all(&parts)
            }
            Bool::Choice(test, when_true, when_false) => {
                let (test, first, second) = (self.truth(test)?, self.truth(when_true)?, self.truth(when_false)?);
                self.gates.choice(test, first, second)
            }
            Bool::Compared(compare, left, right) => match self.compared(*compare, left, right) {
                Some(literal) => literal,
                None if self.reach.is_none() => self.gates.sat.variable(),
                None => return None,
            },
        };
        self.truths.insert(Rc::as_ptr(formula), made);
        Some(made)
    }
}
