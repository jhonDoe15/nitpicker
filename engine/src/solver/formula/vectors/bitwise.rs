//! `&`, `|` and `^` of fixed-width values, read unsigned: a mask of low bits is a remainder, anything else is said
//! bit by bit, each bit a whole unknown that is 0 or 1. `a | b` is `a + b - (a & b)` and `a ^ b` is `a + b - 2(a & b)`.
use super::divide::floored;
use super::ranged::{Ranged, constant, difference, product, sum};
use super::{Derived, Vector, Width, at_most, compared, index_of, wrapped};
use crate::solver::formula::encode::Encoding;
use crate::solver::formula::{Arith, Compare};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use std::rc::Rc;

fn bit(encoding: &mut Encoding) -> Ranged {
    let value = Rc::new(Arith::Unknown(encoding.fresh_whole()));
    at_most(encoding, &BigInt::zero(), &value, &BigInt::one());
    unit(value)
}

fn weighted(parts: &[Ranged]) -> Ranged {
    let mut total = constant(&BigInt::zero());
    for (place, part) in parts.iter().enumerate() {
        total = sum(&total, &product(part, &constant(&(BigInt::one() << place))));
    }
    total
}

/// The bits of a value that is at least zero, lowest first, as many as its largest value has.
fn bits_of(encoding: &mut Encoding, value: &Ranged) -> Vec<Ranged> {
    let length = usize::try_from(value.most.bits()).unwrap_or(0);
    if let Some(known) = value.known() {
        return (0..length)
            .map(|place| constant(&BigInt::from(u8::from(known.bit(place as u64)))))
            .collect();
    }
    let own = match value.value.as_ref() {
        Arith::Unknown(unknown) => Some(*unknown),
        _ => None,
    };
    if let Some(known) = own
        .and_then(|unknown| encoding.bits_of.get(&unknown))
        .filter(|known| known.len() == length)
    {
        return known
            .iter()
            .map(|unknown| unit(Rc::new(Arith::Unknown(*unknown))))
            .collect();
    }
    let mark = encoding.facts.len();
    let parts: Vec<Ranged> = (0..length).map(|_| bit(encoding)).collect();
    encoding
        .facts
        .push(compared(Compare::Equal, &value.value, &weighted(&parts).value));
    encoding.follows_from(mark);
    let made: Vec<usize> = parts.iter().map(index_of).collect();
    encoding.derived.push(Derived::Bits {
        value: value.value.clone(),
        bits: made.clone(),
    });
    if let Some(unknown) = own {
        encoding.bits_of.insert(unknown, made);
    }
    parts
}

fn unit(value: Rc<Arith>) -> Ranged {
    Ranged {
        value,
        least: BigInt::zero(),
        most: BigInt::one(),
    }
}

fn same(left: &Ranged, right: &Ranged) -> bool {
    match (left.value.as_ref(), right.value.as_ref()) {
        (Arith::Unknown(one), Arith::Unknown(other)) => one == other,
        _ => Rc::ptr_eq(&left.value, &right.value),
    }
}

fn is_low_mask(mask: &BigInt) -> bool {
    let next: BigInt = mask + 1;
    next.is_positive() && (&next & (&next - 1u8)).is_zero()
}

/// `value & mask` for a constant mask.
pub fn masked(encoding: &mut Encoding, value: &Ranged, mask: &BigInt, bits: u32) -> Ranged {
    if let Some(known) = value.known() {
        return constant(&(known & mask));
    }
    if mask.is_zero() {
        return constant(mask);
    }
    if is_low_mask(mask) {
        return if *mask >= value.most {
            value.clone()
        } else {
            floored(encoding, value, &(mask + 1)).1
        };
    }
    let top = mask.bits();
    let lowest = mask.trailing_zeros().unwrap_or(0);
    let window = BigInt::one() << top;
    let low = if value.most < window {
        value.clone()
    } else {
        floored(encoding, value, &window).1
    };
    let middle = if lowest == 0 {
        low
    } else {
        floored(encoding, &low, &(BigInt::one() << lowest)).0
    };
    let parts = bits_of(encoding, &middle);
    let mut result = constant(&BigInt::zero());
    for (place, part) in parts.iter().enumerate() {
        let at = lowest + place as u64;
        if mask.bit(at) {
            result = sum(&result, &product(part, &constant(&(BigInt::one() << at))));
        }
    }
    if result.known().is_none() {
        result.least = BigInt::zero();
        result.most = mask.clone().min(value.most.clone()).min((BigInt::one() << bits) - 1);
    }
    result
}

/// The bits two values have in common; only as many low bits as the smaller value can have matter.
fn both(encoding: &mut Encoding, left: &Ranged, right: &Ranged) -> Ranged {
    let length = left.most.bits().min(right.most.bits());
    let window = BigInt::one() << length;
    let low = |encoding: &mut Encoding, value: &Ranged| {
        if value.most < window {
            value.clone()
        } else {
            floored(encoding, value, &window).1
        }
    };
    let (one, other) = (low(encoding, left), low(encoding, right));
    let (first, second) = (bits_of(encoding, &one), bits_of(encoding, &other));
    let mark = encoding.facts.len();
    let mut kept = Vec::new();
    for (one, other) in first.iter().zip(&second) {
        let common = bit(encoding);
        encoding.derived.push(Derived::Common {
            common: index_of(&common),
            one: one.value.clone(),
            other: other.value.clone(),
        });
        encoding
            .facts
            .push(compared(Compare::AtMost, &common.value, &one.value));
        encoding
            .facts
            .push(compared(Compare::AtMost, &common.value, &other.value));
        let floor = difference(&sum(one, other), &constant(&BigInt::one()));
        encoding
            .facts
            .push(compared(Compare::AtMost, &floor.value, &common.value));
        kept.push(common);
    }
    encoding.follows_from(mark);
    let mut result = weighted(&kept);
    result.least = BigInt::zero();
    result.most.clone_from((&left.most).min(&right.most));
    result
}

fn and(encoding: &mut Encoding, left: &Ranged, right: &Ranged, bits: u32) -> Ranged {
    match (left.known(), right.known()) {
        (Some(one), Some(other)) => constant(&(one & other)),
        (Some(mask), None) => masked(encoding, right, mask, bits),
        (None, Some(mask)) => masked(encoding, left, mask, bits),
        (None, None) if same(left, right) => left.clone(),
        (None, None) => both(encoding, left, right),
    }
}

/// `and`, `or` and `xor` of the operands' bits, read in the node's width.
pub fn joined(encoding: &mut Encoding, operator: &str, left: &Vector, right: &Vector, width: Width) -> Vector {
    let unsigned = width.with_sign(false);
    let (first, second) = (left.read_as(encoding, unsigned), right.read_as(encoding, unsigned));
    let common = and(encoding, &first, &second, width.bits);
    let top = width.span() - 1;
    let total = sum(&first, &second);
    let mut result = match operator {
        "&" => common,
        "|" => difference(&total, &common),
        _ => difference(&total, &product(&constant(&BigInt::from(2)), &common)),
    };
    if result.known().is_none() {
        let floor = if operator == "|" {
            (&first.least).max(&second.least).clone()
        } else {
            BigInt::zero()
        };
        result.least = result.least.max(floor);
        result.most = result.most.min((&first.most + &second.most).min(top));
    }
    wrapped(encoding, &result, width)
}
