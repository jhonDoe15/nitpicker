//! The unknowns fixed-width operations add are functions of the values they come from: wrap-around laps, quotients,
//! remainders and bits. When the search finds numbers whose products are wrong, these recompute every added unknown
//! from the true values, in the order they were made, so the numbers can be checked again as a whole.
use crate::solver::formula::{Arith, Bool, Compare};
use crate::solver::numbers::Rational;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, Zero};
use std::rc::Rc;

#[derive(Debug)]
pub enum Derived {
    Wrap {
        result: usize,
        laps: usize,
        value: Rc<Arith>,
        least: BigInt,
        span: BigInt,
    },
    Floor {
        quotient: usize,
        value: Rc<Arith>,
        divisor: BigInt,
    },
    Division {
        quotient: usize,
        remainder: usize,
        value: Rc<Arith>,
        divisor: Rc<Arith>,
        signed: bool,
    },
    Bits {
        value: Rc<Arith>,
        bits: Vec<usize>,
    },
    Common {
        common: usize,
        one: Rc<Arith>,
        other: Rc<Arith>,
    },
}

pub struct Values<'a> {
    pub numbers: &'a mut [Rational],
    pub flag: &'a dyn Fn(usize) -> bool,
}

impl Values<'_> {
    pub fn number(&self, arith: &Arith) -> Option<Rational> {
        Some(match arith {
            Arith::Constant(value) => value.clone(),
            Arith::Unknown(unknown) => self.numbers.get(*unknown)?.clone(),
            Arith::Negated(operand) => self.number(operand)?.neg(),
            Arith::Sum(left, right) => self.number(left)?.add(&self.number(right)?),
            Arith::Difference(left, right) => self.number(left)?.sub(&self.number(right)?),
            Arith::Product(left, right) => self.number(left)?.mul(&self.number(right)?),
            Arith::Choice(test, when_true, when_false) => {
                self.number(if self.truth(test)? { when_true } else { when_false })?
            }
        })
    }

    pub fn truth(&self, formula: &Bool) -> Option<bool> {
        Some(match formula {
            Bool::Constant(value) => *value,
            Bool::Flag(flag) => (self.flag)(*flag),
            Bool::Not(operand) => !self.truth(operand)?,
            Bool::All(parts) => parts
                .iter()
                .map(|part| self.truth(part))
                .collect::<Option<Vec<bool>>>()?
                .into_iter()
                .all(|holds| holds),
            Bool::Any(parts) => parts
                .iter()
                .map(|part| self.truth(part))
                .collect::<Option<Vec<bool>>>()?
                .into_iter()
                .any(|holds| holds),
            Bool::Choice(test, when_true, when_false) => {
                self.truth(if self.truth(test)? { when_true } else { when_false })?
            }
            Bool::Compared(compare, left, right) => {
                let (first, second) = (self.number(left)?, self.number(right)?);
                match compare {
                    Compare::Below => first < second,
                    Compare::AtMost => first <= second,
                    Compare::Equal => first == second,
                }
            }
        })
    }

    fn whole(&self, arith: &Arith) -> Option<BigInt> {
        self.number(arith)
            .filter(Rational::is_integer)
            .map(|value| value.numerator().clone())
    }

    fn set(&mut self, unknown: usize, value: &BigInt) -> Option<()> {
        *self.numbers.get_mut(unknown)? = Rational::of_integer(value.clone());
        Some(())
    }

    fn divided(
        &mut self,
        (quotient, remainder): (usize, usize),
        value: &BigInt,
        divisor: &BigInt,
        signed: bool,
    ) -> Option<()> {
        let (whole, left) = match (divisor.is_zero(), signed) {
            (true, _) => (BigInt::zero(), BigInt::zero()),
            (false, true) => (value / divisor, value % divisor),
            (false, false) => value.div_mod_floor(divisor),
        };
        self.set(quotient, &whole)?;
        self.set(remainder, &left)
    }

    /// Recomputes one added unknown, or nothing when a value it reads is not whole.
    pub fn derive(&mut self, derived: &Derived) -> Option<()> {
        match derived {
            Derived::Wrap {
                result,
                laps,
                value,
                least,
                span,
            } => {
                let whole = self.whole(value)?;
                let turns = (&whole - least).div_floor(span);
                self.set(*laps, &turns)?;
                self.set(*result, &(whole - span * turns))
            }
            Derived::Floor {
                quotient,
                value,
                divisor,
            } => {
                let whole = self.whole(value)?;
                self.set(*quotient, &whole.div_floor(divisor))
            }
            Derived::Division {
                quotient,
                remainder,
                value,
                divisor,
                signed,
            } => {
                let (whole, by) = (self.whole(value)?, self.whole(divisor)?);
                self.divided((*quotient, *remainder), &whole, &by, *signed)
            }
            Derived::Bits { value, bits } => {
                let whole = self.whole(value)?;
                if whole.is_negative() {
                    return None;
                }
                bits.iter()
                    .enumerate()
                    .try_for_each(|(place, bit)| self.set(*bit, &BigInt::from(u8::from(whole.bit(place as u64)))))
            }
            Derived::Common { common, one, other } => {
                let both = self.whole(one)?.is_one() && self.whole(other)?.is_one();
                self.set(*common, &BigInt::from(u8::from(both)))
            }
        }
    }
}
