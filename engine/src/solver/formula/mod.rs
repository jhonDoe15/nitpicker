//! The question as a formula: number expressions, yes/no expressions over them, and the unknowns both read.
mod atoms;
mod constants;
pub mod encode;
pub mod lower;
mod numbers;
pub mod polynomial;
mod products;
pub mod vectors;

use super::numbers::Rational;
pub use numbers::bounds_of;
use std::rc::Rc;

#[derive(Debug)]
pub enum Arith {
    Constant(Rational),
    Unknown(usize),
    Negated(Rc<Arith>),
    Sum(Rc<Arith>, Rc<Arith>),
    Difference(Rc<Arith>, Rc<Arith>),
    Product(Rc<Arith>, Rc<Arith>),
    Choice(Rc<Bool>, Rc<Arith>, Rc<Arith>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Compare {
    Below,
    AtMost,
    Equal,
}

#[derive(Debug)]
pub enum Bool {
    Constant(bool),
    Flag(usize),
    Not(Rc<Bool>),
    All(Vec<Rc<Bool>>),
    Any(Vec<Rc<Bool>>),
    Choice(Rc<Bool>, Rc<Bool>, Rc<Bool>),
    Compared(Compare, Rc<Arith>, Rc<Arith>),
}

/// Why a question cannot be put to the solver; the answer is then "open", as when the JavaScript solver throws.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    FractionAmongWholeNumbers,
    MissingOperand,
    TooManyCases,
    TooMuchWork,
    UnknownOperator,
    MixedSorts,
}
