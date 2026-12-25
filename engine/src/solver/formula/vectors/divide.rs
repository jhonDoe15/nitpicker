//! Division, remainder and shifts of fixed-width values, as the SMT-LIB bit-vector operations define them: signed
//! division rounds toward zero, a zero divisor gives -1 or 1 (unsigned: all ones) and leaves the remainder as the
//! dividend, and a shift count is taken modulo the width.
use super::ranged::{Ranged, choice, constant, difference, product, sum};
use super::{Derived, Vector, Width, bitwise, compared, index_of, wrapped};
use crate::solver::formula::encode::Encoding;
use crate::solver::formula::{Arith, Bool, Compare};
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, Zero};
use std::rc::Rc;

fn fresh(encoding: &mut Encoding, least: BigInt, most: BigInt) -> Ranged {
    let value = Rc::new(Arith::Unknown(encoding.fresh_whole()));
    super::at_most(encoding, &least, &value, &most);
    Ranged { value, least, most }
}

fn zero() -> Ranged {
    constant(&BigInt::zero())
}

fn holds(compare: Compare, left: &Ranged, right: &Ranged) -> Rc<Bool> {
    compared(compare, &left.value, &right.value)
}

/// `value = divisor * quotient + remainder` with `0 <= remainder < divisor`, for a positive constant divisor.
pub fn floored(encoding: &mut Encoding, value: &Ranged, divisor: &BigInt) -> (Ranged, Ranged) {
    let mark = encoding.facts.len();
    let (first, last) = (value.least.div_floor(divisor), value.most.div_floor(divisor));
    let quotient = if first == last {
        constant(&first)
    } else {
        fresh(encoding, first, last)
    };
    if quotient.known().is_none() {
        encoding.derived.push(Derived::Floor {
            quotient: index_of(&quotient),
            value: value.value.clone(),
            divisor: divisor.clone(),
        });
    }
    let taken = product(&constant(divisor), &quotient);
    let left = difference(value, &taken);
    if quotient.known().is_none() {
        let top = constant(&(divisor - 1));
        encoding.facts.push(holds(Compare::AtMost, &zero(), &left));
        encoding.facts.push(holds(Compare::AtMost, &left, &top));
        if divisor.trailing_zeros() == Some(divisor.bits() - 1) {
            encoding.follows_from(mark);
        }
    }
    let remainder = Ranged {
        value: left.value,
        least: left.least.max(BigInt::zero()),
        most: left.most.min(divisor - 1),
    };
    (quotient, remainder)
}

fn mirrored(value: &Ranged) -> Ranged {
    Ranged {
        value: Rc::new(Arith::Negated(value.value.clone())),
        least: -&value.most,
        most: -&value.least,
    }
}

fn bound(value: &Ranged) -> BigInt {
    value.least.abs().max(value.most.abs())
}

/// Quotient and remainder of `value / divisor` rounded toward zero, for any divisor, zero included.
fn truncated(encoding: &mut Encoding, value: &Ranged, divisor: &Ranged, ones: &BigInt) -> (Ranged, Ranged) {
    let zero_divisor = holds(Compare::Equal, divisor, &zero());
    let below_zero = holds(Compare::Below, value, &zero());
    let by_zero = choice(&below_zero, &constant(&BigInt::from(1)), &constant(ones));
    if divisor.known().is_some_and(Zero::is_zero) {
        return (by_zero, value.clone());
    }
    if let Some(known) = divisor.known().filter(|known| !known.is_zero()) {
        if !value.least.is_negative() || !value.most.is_positive() {
            let flipped = value.most.is_positive();
            let magnitude = if flipped { value.clone() } else { mirrored(value) };
            let (quotient, remainder) = floored(encoding, &magnitude, &known.abs());
            let quotient = if flipped == known.is_positive() {
                quotient
            } else {
                mirrored(&quotient)
            };
            return (quotient, if flipped { remainder } else { mirrored(&remainder) });
        }
    }
    let (most_quotient, most_remainder) = (bound(value), (bound(divisor) - BigInt::one()).max(BigInt::zero()));
    let quotient = fresh(encoding, -&most_quotient, most_quotient);
    let remainder = fresh(encoding, -&most_remainder, most_remainder);
    let made = (index_of(&quotient), index_of(&remainder));
    encoding.derived.push(Derived::Division {
        quotient: made.0,
        remainder: made.1,
        value: value.value.clone(),
        divisor: divisor.value.clone(),
        signed: true,
    });
    let rebuilt = sum(&product(divisor, &quotient), &remainder);
    let toward_zero = Rc::new(Bool::Any(vec![
        Rc::new(Bool::All(vec![
            holds(Compare::AtMost, &zero(), value),
            holds(Compare::AtMost, &zero(), &remainder),
        ])),
        Rc::new(Bool::All(vec![
            below_zero.clone(),
            holds(Compare::AtMost, &remainder, &zero()),
        ])),
    ]));
    let (positive, negative) = (
        holds(Compare::Below, &zero(), divisor),
        holds(Compare::Below, divisor, &zero()),
    );
    let inside = |low: &Ranged, high: &Ranged| {
        vec![
            holds(Compare::Below, low, &remainder),
            holds(Compare::Below, &remainder, high),
        ]
    };
    let smaller = Rc::new(Bool::Any(vec![
        Rc::new(Bool::All(
            [vec![positive], inside(&mirrored(divisor), divisor)].concat(),
        )),
        Rc::new(Bool::All(
            [vec![negative], inside(divisor, &mirrored(divisor))].concat(),
        )),
    ]));
    let defined = Rc::new(Bool::All(vec![
        holds(Compare::Equal, value, &rebuilt),
        toward_zero,
        smaller,
    ]));
    encoding
        .facts
        .push(Rc::new(Bool::Any(vec![zero_divisor.clone(), defined])));
    (
        choice(&zero_divisor, &by_zero, &quotient),
        choice(&zero_divisor, value, &remainder),
    )
}

/// Quotient and remainder of unsigned `value / divisor`, for any divisor, zero included.
fn unsigned(encoding: &mut Encoding, value: &Ranged, divisor: &Ranged, ones: &BigInt) -> (Ranged, Ranged) {
    if let Some(known) = divisor.known() {
        return if known.is_zero() {
            (constant(ones), value.clone())
        } else {
            floored(encoding, value, known)
        };
    }
    let zero_divisor = holds(Compare::Equal, divisor, &zero());
    let quotient = fresh(encoding, BigInt::zero(), value.most.clone().max(BigInt::zero()));
    let remainder = fresh(
        encoding,
        BigInt::zero(),
        (&divisor.most - BigInt::one()).max(BigInt::zero()),
    );
    let made = (index_of(&quotient), index_of(&remainder));
    encoding.derived.push(Derived::Division {
        quotient: made.0,
        remainder: made.1,
        value: value.value.clone(),
        divisor: divisor.value.clone(),
        signed: false,
    });
    let rebuilt = sum(&product(divisor, &quotient), &remainder);
    let defined = Rc::new(Bool::All(vec![
        holds(Compare::Equal, value, &rebuilt),
        holds(Compare::Below, &remainder, divisor),
    ]));
    encoding
        .facts
        .push(Rc::new(Bool::Any(vec![zero_divisor.clone(), defined])));
    (
        choice(&zero_divisor, &constant(ones), &quotient),
        choice(&zero_divisor, value, &remainder),
    )
}

/// `sdiv`/`srem` for a signed node, `udiv`/`urem` for an unsigned one; with `nonZeroDivisors` the divisor is not zero.
pub fn divided(encoding: &mut Encoding, operator: &str, left: &Vector, right: &Vector, width: Width) -> Vector {
    let (value, divisor) = (left.read_as(encoding, width), right.read_as(encoding, width));
    if encoding.non_zero_divisors() {
        encoding
            .facts
            .push(Rc::new(Bool::Not(holds(Compare::Equal, &divisor, &zero()))));
    }
    let ones = if width.signed {
        BigInt::from(-1)
    } else {
        width.span() - 1
    };
    let (quotient, remainder) = if width.signed {
        truncated(encoding, &value, &divisor, &ones)
    } else {
        unsigned(encoding, &value, &divisor, &ones)
    };
    wrapped(encoding, if operator == "/" { &quotient } else { &remainder }, width)
}

fn shifted_by(encoding: &mut Encoding, operator: &str, left: &Vector, count: u32, width: Width) -> Ranged {
    let power = BigInt::from(1) << count;
    let result = if operator == "<<" {
        product(&left.ranged(), &constant(&power))
    } else {
        let read = left.read_as(encoding, width.with_sign(operator == ">>"));
        floored(encoding, &read, &power).0
    };
    wrapped(encoding, &result, width).ranged()
}

/// `shl`, `shr` (arithmetic) and `lshr` by the count's bits masked with `width - 1`.
pub fn shifted(encoding: &mut Encoding, operator: &str, left: &Vector, right: &Vector, width: Width) -> Vector {
    let unsigned = right.read_as(encoding, width.with_sign(false));
    let count = bitwise::masked(encoding, &unsigned, &BigInt::from(width.bits - 1), width.bits);
    let (first, last) = (count.least.clone(), count.most.clone());
    let to_u32 = |value: &BigInt| u32::try_from(value).unwrap_or(0);
    let mut result = shifted_by(encoding, operator, left, to_u32(&last), width);
    let mut step = last;
    while step > first {
        step -= 1;
        let chosen = shifted_by(encoding, operator, left, to_u32(&step), width);
        let picked = holds(Compare::Equal, &count, &constant(&step));
        result = choice(&picked, &chosen, &result);
    }
    wrapped(encoding, &result, width)
}
