//! A number plus a multiple of an infinitely small step, which turns `x < 3` into the bound `x <= 3 - step`.
use super::Rational;
use std::cmp::Ordering;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Delta {
    pub value: Rational,
    pub steps: Rational,
}

impl Delta {
    pub fn zero() -> Delta {
        Delta {
            value: Rational::zero(),
            steps: Rational::zero(),
        }
    }

    pub fn exact(value: Rational) -> Delta {
        Delta {
            value,
            steps: Rational::zero(),
        }
    }

    pub fn just_below(value: Rational) -> Delta {
        Delta {
            value,
            steps: Rational::whole(-1),
        }
    }

    pub fn add(&self, other: &Delta) -> Delta {
        Delta {
            value: self.value.add(&other.value),
            steps: self.steps.add(&other.steps),
        }
    }

    pub fn sub(&self, other: &Delta) -> Delta {
        Delta {
            value: self.value.sub(&other.value),
            steps: self.steps.sub(&other.steps),
        }
    }

    pub fn scale(&self, factor: &Rational) -> Delta {
        Delta {
            value: self.value.mul(factor),
            steps: self.steps.mul(factor),
        }
    }

    pub fn at_step(&self, step: &Rational) -> Rational {
        self.value.add(&self.steps.mul(step))
    }

    /// The largest step, at most `limit`, for which `self <= upper` still holds as plain numbers.
    pub fn step_limit(&self, upper: &Delta, limit: Rational) -> Rational {
        if self.value < upper.value && self.steps > upper.steps {
            let room = upper.value.sub(&self.value).div(&self.steps.sub(&upper.steps));
            return room.min(limit);
        }
        limit
    }
}

impl Ord for Delta {
    fn cmp(&self, other: &Delta) -> Ordering {
        self.value.cmp(&other.value).then_with(|| self.steps.cmp(&other.steps))
    }
}

impl PartialOrd for Delta {
    fn partial_cmp(&self, other: &Delta) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
