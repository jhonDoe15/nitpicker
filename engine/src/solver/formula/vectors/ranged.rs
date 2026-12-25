//! Whole-number expressions with the least and most they can be; an expression whose least is its most is that number.
use crate::solver::formula::{Arith, Bool};
use crate::solver::numbers::Rational;
use num_bigint::BigInt;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Ranged {
    pub value: Rc<Arith>,
    pub least: BigInt,
    pub most: BigInt,
}

impl Ranged {
    pub fn known(&self) -> Option<&BigInt> {
        (self.least == self.most).then_some(&self.least)
    }

    fn of(value: Arith, least: BigInt, most: BigInt) -> Ranged {
        if least == most {
            return constant(&least);
        }
        Ranged {
            value: Rc::new(value),
            least,
            most,
        }
    }
}

pub fn constant(value: &BigInt) -> Ranged {
    Ranged {
        value: Rc::new(Arith::Constant(Rational::of_integer(value.clone()))),
        least: value.clone(),
        most: value.clone(),
    }
}

pub fn sum(left: &Ranged, right: &Ranged) -> Ranged {
    Ranged::of(
        Arith::Sum(left.value.clone(), right.value.clone()),
        &left.least + &right.least,
        &left.most + &right.most,
    )
}

pub fn difference(left: &Ranged, right: &Ranged) -> Ranged {
    Ranged::of(
        Arith::Difference(left.value.clone(), right.value.clone()),
        &left.least - &right.most,
        &left.most - &right.least,
    )
}

pub fn product(left: &Ranged, right: &Ranged) -> Ranged {
    let corners = [
        &left.least * &right.least,
        &left.least * &right.most,
        &left.most * &right.least,
        &left.most * &right.most,
    ];
    let least = corners.iter().min().cloned().unwrap_or_default();
    let most = corners.iter().max().cloned().unwrap_or_default();
    Ranged::of(Arith::Product(left.value.clone(), right.value.clone()), least, most)
}

pub fn choice(test: &Rc<Bool>, when_true: &Ranged, when_false: &Ranged) -> Ranged {
    let least = (&when_true.least).min(&when_false.least).clone();
    let most = (&when_true.most).max(&when_false.most).clone();
    if let Bool::Constant(value) = test.as_ref() {
        return if *value { when_true.clone() } else { when_false.clone() };
    }
    if when_true.known().is_some() && when_true.known() == when_false.known() {
        return when_true.clone();
    }
    Ranged {
        value: Rc::new(Arith::Choice(
            test.clone(),
            when_true.value.clone(),
            when_false.value.clone(),
        )),
        least,
        most,
    }
}
