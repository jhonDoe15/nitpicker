//! Exact numbers for the solver: fractions of big integers, so no answer depends on rounding or overflow.
pub mod delta;

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, Zero};
use std::cmp::Ordering;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Rational {
    numerator: BigInt,
    denominator: BigInt,
}

impl Rational {
    pub fn new(numerator: &BigInt, denominator: &BigInt) -> Rational {
        let divisor = numerator.gcd(denominator);
        let sign = if denominator.is_negative() {
            -BigInt::one()
        } else {
            BigInt::one()
        };
        if divisor.is_zero() {
            return Rational::zero();
        }
        Rational {
            numerator: numerator / &divisor * &sign,
            denominator: denominator / &divisor * &sign,
        }
    }

    pub fn zero() -> Rational {
        Rational {
            numerator: BigInt::zero(),
            denominator: BigInt::one(),
        }
    }

    pub fn one() -> Rational {
        Rational::whole(1)
    }

    pub fn whole(value: i64) -> Rational {
        Rational {
            numerator: BigInt::from(value),
            denominator: BigInt::one(),
        }
    }

    pub fn of_integer(value: BigInt) -> Rational {
        Rational {
            numerator: value,
            denominator: BigInt::one(),
        }
    }

    /// A number written as `-?digits(.digits)?`.
    pub fn of_decimal(text: &str) -> Option<Rational> {
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let digits: BigInt = format!("{whole}{fraction}").parse().ok()?;
        let scale = num_traits::pow(BigInt::from(10), fraction.len());
        let negative_zero = whole.starts_with('-') && digits.is_zero();
        Some(if negative_zero {
            Rational::zero()
        } else {
            Rational::new(&digits, &scale)
        })
    }

    pub fn is_zero(&self) -> bool {
        self.numerator.is_zero()
    }

    pub fn is_positive(&self) -> bool {
        self.numerator.is_positive()
    }

    pub fn is_negative(&self) -> bool {
        self.numerator.is_negative()
    }

    pub fn is_integer(&self) -> bool {
        self.denominator.is_one()
    }

    pub fn numerator(&self) -> &BigInt {
        &self.numerator
    }

    pub fn denominator(&self) -> &BigInt {
        &self.denominator
    }

    pub fn floor(&self) -> Rational {
        Rational::of_integer(self.numerator.div_floor(&self.denominator))
    }

    pub fn ceil(&self) -> Rational {
        self.neg().floor().neg()
    }

    pub fn neg(&self) -> Rational {
        Rational {
            numerator: -&self.numerator,
            denominator: self.denominator.clone(),
        }
    }

    pub fn add(&self, other: &Rational) -> Rational {
        Rational::new(
            &(&self.numerator * &other.denominator + &other.numerator * &self.denominator),
            &(&self.denominator * &other.denominator),
        )
    }

    pub fn sub(&self, other: &Rational) -> Rational {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Rational) -> Rational {
        Rational::new(
            &(&self.numerator * &other.numerator),
            &(&self.denominator * &other.denominator),
        )
    }

    pub fn div(&self, other: &Rational) -> Rational {
        Rational::new(
            &(&self.numerator * &other.denominator),
            &(&self.denominator * &other.numerator),
        )
    }
}

impl Default for Rational {
    fn default() -> Rational {
        Rational::zero()
    }
}

impl Ord for Rational {
    fn cmp(&self, other: &Rational) -> Ordering {
        (&self.numerator * &other.denominator).cmp(&(&other.numerator * &self.denominator))
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, other: &Rational) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
