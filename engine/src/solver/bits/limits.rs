//! Where the bits of each unknown come from, and the least and most every expression can be.
use super::numbers::Circuit;
use crate::solver::formula::Arith;
use crate::solver::formula::vectors::Derived;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{Signed, Zero};
use std::rc::Rc;

pub type Limits = (BigInt, BigInt);

/// Where the bits of an unknown come from.
#[derive(Clone)]
pub enum Source {
    /// Any number between two limits.
    Free(Limits),
    /// The low bits of a value, read signed or not.
    Low {
        value: Rc<Arith>,
        bits: usize,
        signed: bool,
    },
    /// A value without its low bits.
    High {
        value: Rc<Arith>,
        dropped: usize,
    },
    /// One bit of a value.
    Bit {
        value: Rc<Arith>,
        place: usize,
    },
    Both(Rc<Arith>, Rc<Arith>),
}

pub fn needed((least, most): &Limits) -> usize {
    let below: BigInt = if least.is_negative() {
        -least - 1
    } else {
        BigInt::zero()
    };
    let above = if most.is_negative() {
        BigInt::zero()
    } else {
        most.clone()
    };
    usize::try_from(below.bits().max(above.bits())).unwrap_or(usize::MAX - 1) + 1
}

fn farthest((least, most): &Limits) -> BigInt {
    least.abs().max(most.abs())
}

fn around(most: BigInt) -> Limits {
    let most = most.max(BigInt::zero());
    (-&most, most)
}

pub fn from_zero(most: BigInt) -> Limits {
    (BigInt::zero(), most.max(BigInt::zero()))
}

fn low_bits(span: &BigInt) -> usize {
    usize::try_from(span.bits() - 1).unwrap_or(0)
}

fn is_power(value: &BigInt) -> bool {
    value.is_positive() && value.trailing_zeros() == Some(value.bits() - 1)
}

impl Circuit<'_> {
    /// Wires the unknowns that fixed-width operations added; nothing when a value they come from is not whole.
    pub fn wired(&mut self) -> Option<()> {
        let encoding = self.encoding;
        encoding.derived.iter().try_for_each(|derived| self.wire(derived))
    }

    fn wire(&mut self, derived: &Derived) -> Option<()> {
        match derived {
            Derived::Wrap {
                result,
                value,
                least,
                span,
                ..
            } => {
                let (value, bits, signed) = (value.clone(), low_bits(span), least.is_negative());
                self.sources.insert(*result, Source::Low { value, bits, signed });
            }
            Derived::Floor {
                quotient,
                value,
                divisor,
            } if is_power(divisor) => {
                self.sources.insert(
                    *quotient,
                    Source::High {
                        value: value.clone(),
                        dropped: low_bits(divisor),
                    },
                );
            }
            Derived::Floor {
                quotient,
                value,
                divisor,
            } => {
                let (least, most) = self.limits_of(value)?;
                self.sources.insert(
                    *quotient,
                    Source::Free((least.div_floor(divisor), most.div_floor(divisor))),
                );
            }
            Derived::Division {
                quotient,
                remainder,
                value,
                divisor,
                signed,
            } => {
                let (value, divisor) = (self.limits_of(value)?, self.limits_of(divisor)?);
                let (whole, left) = (farthest(&value), farthest(&divisor) - 1);
                let within = if *signed { around } else { from_zero };
                self.sources.insert(*quotient, Source::Free(within(whole)));
                self.sources.insert(*remainder, Source::Free(within(left)));
            }
            Derived::Bits { value, bits } => {
                for (place, bit) in bits.iter().enumerate() {
                    self.sources.insert(
                        *bit,
                        Source::Bit {
                            value: value.clone(),
                            place,
                        },
                    );
                }
            }
            Derived::Common { common, one, other } => {
                self.sources.insert(*common, Source::Both(one.clone(), other.clone()));
            }
        }
        Some(())
    }

    pub(super) fn unknown_limits(&mut self, unknown: usize) -> Option<Limits> {
        if let Some(known) = self.unknown_limits.get(&unknown) {
            return Some(known.clone());
        }
        let limits = match self.sources.get(&unknown).cloned() {
            Some(Source::Free(limits)) => limits,
            Some(Source::Low { bits, signed: true, .. }) => {
                let half = BigInt::from(1) << (bits - 1);
                (-half.clone(), half - 1)
            }
            Some(Source::Low { bits, .. }) => from_zero((BigInt::from(1) << bits) - 1),
            Some(Source::High { value, dropped }) => {
                let (least, most) = self.limits_of(&value)?;
                (least >> dropped, most >> dropped)
            }
            Some(Source::Bit { .. } | Source::Both(..)) => from_zero(BigInt::from(1)),
            None => {
                let limits = around(BigInt::from(1) << self.reach?);
                self.is_narrowed = true;
                self.sources.insert(unknown, Source::Free(limits.clone()));
                limits
            }
        };
        self.unknown_limits.insert(unknown, limits.clone());
        Some(limits)
    }

    /// The least and most an expression can be; nothing for one that is not a whole number.
    pub(super) fn limits_of(&mut self, arith: &Rc<Arith>) -> Option<Limits> {
        if let Some(known) = self.limits.get(&Rc::as_ptr(arith)) {
            return Some(known.clone());
        }
        let limits = match arith.as_ref() {
            Arith::Constant(value) => {
                let whole = Some(value).filter(|value| value.is_integer())?.numerator();
                (whole.clone(), whole.clone())
            }
            Arith::Unknown(unknown) => self.unknown_limits(*unknown)?,
            Arith::Negated(operand) => {
                let (least, most) = self.limits_of(operand)?;
                (-most, -least)
            }
            Arith::Sum(left, right) => {
                let (first, second) = (self.limits_of(left)?, self.limits_of(right)?);
                (first.0 + second.0, first.1 + second.1)
            }
            Arith::Difference(left, right) => {
                let (first, second) = (self.limits_of(left)?, self.limits_of(right)?);
                (first.0 - second.1, first.1 - second.0)
            }
            Arith::Product(left, right) => {
                let (first, second) = (self.limits_of(left)?, self.limits_of(right)?);
                let corners = [
                    &first.0 * &second.0,
                    &first.0 * &second.1,
                    &first.1 * &second.0,
                    &first.1 * &second.1,
                ];
                (corners.iter().min()?.clone(), corners.iter().max()?.clone())
            }
            Arith::Choice(_, left, right) => {
                let (first, second) = (self.limits_of(left)?, self.limits_of(right)?);
                (first.0.min(second.0), first.1.max(second.1))
            }
        };
        self.limits.insert(Rc::as_ptr(arith), limits.clone());
        Some(limits)
    }
}
