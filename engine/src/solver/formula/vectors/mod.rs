//! `shared/logic/bitvectors/encode.mts`: Java, Kotlin and Go numbers of a fixed bit width. Each is the whole number
//! its bits stand for, signed or not; a result that leaves the range wraps around by a whole multiple of two to the
//! width, said with a fresh whole unknown. Every operation is defined for all operands, so its facts hold globally.
mod bitwise;
pub mod derived;
mod divide;
mod literal;
mod ranged;
pub mod repeated;

use super::{Arith, Bool, Compare, Refusal};
use crate::solver::formula::encode::Encoding;
use crate::typescript::rules::logic_terms::Term;
pub use derived::Derived;
use num_bigint::BigInt;
use ranged::{Ranged, choice, constant, difference, product, sum};
use repeated::Operation;
use std::rc::Rc;

const LEAST_COMPARED_BITS: u32 = 32;
const MOST_BITS: u32 = 1024;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Width {
    pub bits: u32,
    pub signed: bool,
}

impl Width {
    fn span(self) -> BigInt {
        BigInt::from(1) << self.bits
    }

    pub fn range(self) -> (BigInt, BigInt) {
        if self.signed {
            let half = BigInt::from(1) << (self.bits - 1);
            (-half.clone(), half - 1)
        } else {
            (BigInt::from(0), self.span() - 1)
        }
    }

    fn with_sign(self, signed: bool) -> Width {
        Width {
            bits: self.bits,
            signed,
        }
    }

    /// The number in this width's range that has the same low bits as `value`.
    pub fn wrapped(self, value: &BigInt) -> BigInt {
        use num_integer::Integer;
        let (least, _) = self.range();
        (value - &least).mod_floor(&self.span()) + least
    }
}

/// A fixed-width value: the whole number its bits stand for, and the least and most it can be.
#[derive(Clone, Debug)]
pub struct Vector {
    pub value: Rc<Arith>,
    pub width: Width,
    least: BigInt,
    most: BigInt,
}

impl Vector {
    fn ranged(&self) -> Ranged {
        Ranged {
            value: self.value.clone(),
            least: self.least.clone(),
            most: self.most.clone(),
        }
    }

    /// `resized` then read in `width`: the bits kept or extended by this value's own sign, read as `width` says.
    fn read_as(&self, encoding: &mut Encoding, width: Width) -> Ranged {
        wrapped(encoding, &self.ranged(), width).ranged()
    }
}

fn compared(compare: Compare, left: &Rc<Arith>, right: &Rc<Arith>) -> Rc<Bool> {
    Rc::new(Bool::Compared(compare, left.clone(), right.clone()))
}

fn at_most(encoding: &mut Encoding, least: &BigInt, value: &Rc<Arith>, most: &BigInt) {
    encoding
        .facts
        .push(compared(Compare::AtMost, &constant(least).value, value));
    encoding
        .facts
        .push(compared(Compare::AtMost, value, &constant(most).value));
}

/// `value` read in `width`: itself when it fits, else the number with the same low bits.
pub fn wrapped(encoding: &mut Encoding, value: &Ranged, width: Width) -> Vector {
    use num_integer::Integer;
    let (low, high) = width.range();
    if value.least >= low && value.most <= high {
        return Vector {
            value: value.value.clone(),
            width,
            least: value.least.clone(),
            most: value.most.clone(),
        };
    }
    let span = width.span();
    let (first, last) = (
        (&value.least - &low).div_floor(&span),
        (&value.most - &low).div_floor(&span),
    );
    if first == last {
        let shifted = difference(value, &constant(&(&span * &first)));
        return Vector {
            value: shifted.value,
            width,
            least: shifted.least,
            most: shifted.most,
        };
    }
    let own = match value.value.as_ref() {
        Arith::Unknown(unknown) => Some((*unknown, width)),
        _ => None,
    };
    if let Some(made) = own.and_then(|key| encoding.wraps.get(&key)) {
        return made.clone();
    }
    let mark = encoding.facts.len();
    let laps = encoding.fresh_whole();
    let result = encoding.fresh_whole();
    let unknown = Rc::new(Arith::Unknown(result));
    let turns = Ranged {
        value: Rc::new(Arith::Unknown(laps)),
        least: first,
        most: last,
    };
    at_most(encoding, &turns.least, &turns.value, &turns.most);
    at_most(encoding, &low, &unknown, &high);
    let defined = difference(value, &product(&constant(&span), &turns));
    encoding.facts.push(compared(Compare::Equal, &unknown, &defined.value));
    encoding.follows_from(mark);
    encoding.derived.push(Derived::Wrap {
        result,
        laps,
        value: value.value.clone(),
        least: low.clone(),
        span,
    });
    let made = Vector {
        value: unknown,
        width,
        least: low,
        most: high,
    };
    if let Some(key) = own {
        encoding.wraps.insert(key, made.clone());
    }
    made
}

/// `vectorAtom`: one unknown for each stable leaf, in its width's range. The same leaf read in another sign is the
/// same bits.
pub fn atom(encoding: &mut Encoding, made: (usize, Width), width: Width, fresh: bool) -> Result<Vector, Refusal> {
    let (unknown, own) = made;
    if own.bits != width.bits {
        return Err(Refusal::MixedSorts);
    }
    let (least, most) = own.range();
    let value = Rc::new(Arith::Unknown(unknown));
    if fresh {
        at_most(encoding, &least, &value, &most);
    }
    Ok(wrapped(encoding, &Ranged { value, least, most }, width))
}

/// The unknown a fresh value stands for.
fn index_of(value: &Ranged) -> usize {
    match value.value.as_ref() {
        Arith::Unknown(unknown) => *unknown,
        _ => usize::MAX,
    }
}

pub fn negated(value: &Ranged) -> Ranged {
    Ranged {
        value: Rc::new(Arith::Negated(value.value.clone())),
        least: -&value.most,
        most: -&value.least,
    }
}

fn absolute(encoding: &mut Encoding, operand: &Vector, width: Width) -> Vector {
    let signed = width.with_sign(true);
    let read = operand.read_as(encoding, signed);
    let flipped = wrapped(encoding, &negated(&read), signed).ranged();
    let below_zero = compared(Compare::Below, &read.value, &constant(&BigInt::from(0)).value);
    wrapped(encoding, &choice(&below_zero, &flipped, &read), width)
}

fn unary(encoding: &mut Encoding, operator: Option<&str>, operand: &Vector, width: Width) -> Vector {
    let value = operand.ranged();
    match operator {
        Some("-") => wrapped(encoding, &negated(&value), width),
        Some("~") => wrapped(
            encoding,
            &difference(&negated(&value), &constant(&BigInt::from(1))),
            width,
        ),
        _ => wrapped(encoding, &value, width),
    }
}

fn binary(
    encoding: &mut Encoding,
    node: &Term,
    left: &Vector,
    right: &Vector,
    width: Width,
) -> Result<Vector, Refusal> {
    let operator = node.value().ok_or(Refusal::UnknownOperator)?;
    if matches!(operator, "<<" | ">>" | ">>>") {
        return Ok(divide::shifted(encoding, operator, left, right, width));
    }
    let (first, second) = (left.ranged(), right.ranged());
    Ok(match operator {
        "+" => wrapped(encoding, &sum(&first, &second), width),
        "-" => wrapped(encoding, &difference(&first, &second), width),
        "*" => wrapped(encoding, &product(&first, &second), width),
        "/" | "%" => divide::divided(encoding, operator, left, right, width),
        "&" | "|" | "^" => bitwise::joined(encoding, operator, left, right, width),
        _ => return Err(Refusal::UnknownOperator),
    })
}

/// `vectorOf`: the fixed-width value of a node that carries a width, or nothing when an operand has none.
pub fn vector_of(
    encoding: &mut Encoding,
    node: &Term,
    operands: &[Option<Vector>],
    test: Option<&Rc<Bool>>,
) -> Result<Option<Vector>, Refusal> {
    let Some(bits) = node.bits else { return Ok(None) };
    if bits == 0 || bits > MOST_BITS {
        return Err(Refusal::UnknownOperator);
    }
    let width = Width {
        bits,
        signed: node.signed,
    };
    if node.kind == "conditional" {
        let when_true = operands.get(1).ok_or(Refusal::MissingOperand)?;
        let when_false = operands.get(2).ok_or(Refusal::MissingOperand)?;
        let (Some(when_true), Some(when_false)) = (when_true, when_false) else {
            return Ok(None);
        };
        let test = test.ok_or(Refusal::MissingOperand)?;
        let (first, second) = (when_true.read_as(encoding, width), when_false.read_as(encoding, width));
        return Ok(Some(wrapped(encoding, &choice(test, &first, &second), width)));
    }
    if node.kind == "literal" {
        let value = literal::value_of(node.value().ok_or(Refusal::MissingOperand)?).ok_or(Refusal::UnknownOperator)?;
        return Ok(Some(wrapped(encoding, &constant(&value), width)));
    }
    if !matches!(node.kind, "binary" | "unary" | "cast" | "abs") {
        return encoding.vector_atom(node, width).map(Some);
    }
    if operands.iter().any(Option::is_none) {
        return Ok(None);
    }
    let all: Vec<&Vector> = operands.iter().flatten().collect();
    let first = all.first().ok_or(Refusal::MissingOperand)?;
    if let Some(kept) = encoding
        .operations
        .iter()
        .find_map(|operation| operation.result_for(node, width, &all))
    {
        return Ok(Some(kept));
    }
    let made = match node.kind {
        "binary" => binary(encoding, node, first, all.get(1).ok_or(Refusal::MissingOperand)?, width)?,
        "unary" => unary(encoding, node.value(), first, width),
        "cast" => wrapped(encoding, &first.ranged(), width),
        _ => absolute(encoding, first, width),
    };
    encoding.operations.push(Operation::new(node, width, &all, &made));
    Ok(Some(made))
}

fn common(encoding: &mut Encoding, left: &Vector, right: &Vector) -> (Rc<Arith>, Rc<Arith>) {
    let bits = left.width.bits.max(right.width.bits).max(LEAST_COMPARED_BITS);
    let width = Width {
        bits,
        signed: left.width.signed || right.width.signed,
    };
    (
        left.read_as(encoding, width).value,
        right.read_as(encoding, width).value,
    )
}

/// `vectorRelation`: both sides extended to a common width of at least 32 bits and compared signed when either is.
pub fn related(
    encoding: &mut Encoding,
    operator: Option<&str>,
    left: &Vector,
    right: &Vector,
) -> Result<Rc<Bool>, Refusal> {
    let (first, second) = common(encoding, left, right);
    Ok(match operator {
        Some("<") => compared(Compare::Below, &first, &second),
        Some("<=") => compared(Compare::AtMost, &first, &second),
        Some(">") => compared(Compare::Below, &second, &first),
        Some(">=") => compared(Compare::AtMost, &second, &first),
        _ => return Err(Refusal::UnknownOperator),
    })
}

/// `vectorEquality`: the same bits once both sides are extended to the common width.
pub fn equal(encoding: &mut Encoding, left: &Vector, right: &Vector) -> Rc<Bool> {
    let (first, second) = common(encoding, left, right);
    compared(Compare::Equal, &first, &second)
}

/// `vectorBounds`: a value model's bounds on a fixed-width value hold of its bits read signed.
pub fn bounded(encoding: &mut Encoding, vector: &Vector, least: Option<i64>, below: Option<i64>, never_negative: bool) {
    let signed = vector.width.with_sign(true);
    let read = vector.read_as(encoding, signed).value;
    let number = |value: i64| constant(&signed.wrapped(&BigInt::from(value))).value;
    if let Some(least) = least {
        encoding.facts.push(compared(Compare::AtMost, &number(least), &read));
    }
    if let Some(below) = below {
        encoding.facts.push(compared(Compare::Below, &read, &number(below)));
    }
    if never_negative {
        encoding.facts.push(compared(Compare::AtMost, &number(0), &read));
    }
}
