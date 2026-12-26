//! Yes/no circuits as clauses, and sums, products and comparisons of numbers written as bits, lowest first, the last
//! bit standing for the sign.
use super::sat::{FALSE, Lit, Sat, TRUE};
use num_bigint::BigInt;
use num_traits::{One, Signed};
use std::collections::HashMap;

pub type Bits = Vec<Lit>;

/// Past this many variables a question is too large: circuits then stop growing and the question is given up.
const MOST_VARIABLES: usize = 400_000;

pub struct Gates {
    pub sat: Sat,
    both: HashMap<(Lit, Lit), Lit>,
    differ: HashMap<(Lit, Lit), Lit>,
}

/// The bit at `place`, where every place past the last repeats the sign.
pub fn at(bits: &[Lit], place: usize) -> Lit {
    bits[place.min(bits.len() - 1)]
}

pub fn extended(bits: &[Lit], width: usize) -> Bits {
    (0..width).map(|place| at(bits, place)).collect()
}

/// The low `width` bits of a known number.
pub fn written(number: &BigInt, width: usize) -> Bits {
    (0..width as u64).map(|place| FALSE.given(!number.bit(place))).collect()
}

impl Gates {
    pub fn new() -> Gates {
        Gates {
            sat: Sat::new(),
            both: HashMap::new(),
            differ: HashMap::new(),
        }
    }

    pub fn is_too_large(&self) -> bool {
        self.sat.size() > MOST_VARIABLES
    }

    pub fn and(&mut self, left: Lit, right: Lit) -> Lit {
        let (first, second) = (left.min(right), left.max(right));
        if first == TRUE || first == second {
            return second;
        }
        if first == FALSE || first == !second || self.is_too_large() {
            return FALSE;
        }
        if let Some(made) = self.both.get(&(first, second)) {
            return *made;
        }
        let made = self.sat.variable();
        self.sat.require(&[!made, first]);
        self.sat.require(&[!made, second]);
        self.sat.require(&[made, !first, !second]);
        self.both.insert((first, second), made);
        made
    }

    pub fn or(&mut self, left: Lit, right: Lit) -> Lit {
        !self.and(!left, !right)
    }

    /// Whether every literal holds.
    pub fn all(&mut self, parts: &[Lit]) -> Lit {
        let mut kept: Vec<Lit> = parts.iter().copied().filter(|part| *part != TRUE).collect();
        kept.sort_unstable();
        kept.dedup();
        if kept.windows(2).any(|pair| pair[0] == !pair[1]) || kept.contains(&FALSE) || self.is_too_large() {
            return FALSE;
        }
        match kept.as_slice() {
            [] => TRUE,
            [single] => *single,
            [first, second] => self.and(*first, *second),
            _ => {
                let made = self.sat.variable();
                for part in &kept {
                    self.sat.require(&[!made, *part]);
                }
                let broken: Vec<Lit> = kept.iter().map(|part| !*part).chain([made]).collect();
                self.sat.require(&broken);
                made
            }
        }
    }

    pub fn xor(&mut self, left: Lit, right: Lit) -> Lit {
        let positive = |literal: Lit| literal.min(!literal);
        let (first, second) = (positive(left).min(positive(right)), positive(left).max(positive(right)));
        let flipped = (left != positive(left)) != (right != positive(right));
        if first == second {
            return FALSE.given(!flipped);
        }
        if first == TRUE {
            return second.given(flipped);
        }
        if self.is_too_large() {
            return FALSE;
        }
        if let Some(made) = self.differ.get(&(first, second)) {
            return made.given(!flipped);
        }
        let made = self.sat.variable();
        self.sat.require(&[!made, first, second]);
        self.sat.require(&[!made, !first, !second]);
        self.sat.require(&[made, !first, second]);
        self.sat.require(&[made, first, !second]);
        self.differ.insert((first, second), made);
        made.given(!flipped)
    }

    pub fn choice(&mut self, test: Lit, when_true: Lit, when_false: Lit) -> Lit {
        if when_true == when_false {
            return when_true;
        }
        let (first, second) = (self.and(test, when_true), self.and(!test, when_false));
        self.or(first, second)
    }

    /// `left + right + carry` in `width` bits.
    pub fn sum(&mut self, left: &[Lit], right: &[Lit], mut carry: Lit, width: usize) -> Bits {
        let mut total = Vec::with_capacity(width);
        for place in 0..width {
            let (one, other) = (at(left, place), at(right, place));
            let differ = self.xor(one, other);
            total.push(self.xor(differ, carry));
            let (made, passed) = (self.and(one, other), self.and(differ, carry));
            carry = self.or(made, passed);
        }
        total
    }

    pub fn difference(&mut self, left: &[Lit], right: &[Lit], width: usize) -> Bits {
        let flipped: Bits = right.iter().map(|bit| !*bit).collect();
        self.sum(left, &flipped, TRUE, width)
    }

    /// `left * right` in `width` bits: the bits of `left` each add `right` shifted, its sign bit takes it away.
    pub fn product(&mut self, left: &[Lit], right: &[Lit], width: usize) -> Bits {
        let mut total = vec![FALSE; width];
        let sign = left.len() - 1;
        for (place, bit) in left.iter().enumerate().take(width).filter(|(_, bit)| **bit != FALSE) {
            let shifted: Bits = (0..width)
                .map(|to| {
                    if to < place {
                        FALSE
                    } else {
                        self.and(*bit, at(right, to - place))
                    }
                })
                .collect();
            total = if place == sign {
                self.difference(&total, &shifted, width)
            } else {
                self.sum(&total, &shifted, FALSE, width)
            };
        }
        total
    }

    /// A number of `width` bits that is free between two limits.
    pub fn between(&mut self, least: &BigInt, most: &BigInt, width: usize) -> Bits {
        let mut bits: Bits = (1..width).map(|_| self.sat.variable()).collect();
        bits.push(if least.is_negative() {
            self.sat.variable()
        } else {
            FALSE
        });
        let top: BigInt = (BigInt::one() << (width - 1)) - 1;
        for (limit, bound, other) in [(least, -&top - 1, false), (most, top, true)] {
            if *limit != bound {
                let limit = written(limit, width);
                let outside = if other {
                    self.below(&limit, &bits)
                } else {
                    self.below(&bits, &limit)
                };
                self.sat.require(&[!outside]);
            }
        }
        bits
    }

    pub fn equal(&mut self, left: &[Lit], right: &[Lit]) -> Lit {
        let width = left.len().max(right.len());
        let same: Vec<Lit> = (0..width)
            .map(|place| !self.xor(at(left, place), at(right, place)))
            .collect();
        self.all(&same)
    }

    pub fn below(&mut self, left: &[Lit], right: &[Lit]) -> Lit {
        let sign = left.len().max(right.len()) - 1;
        let mut below = FALSE;
        for place in 0..sign {
            let differ = self.xor(at(left, place), at(right, place));
            below = self.choice(differ, at(right, place), below);
        }
        let differ = self.xor(at(left, sign), at(right, sign));
        self.choice(differ, at(left, sign), below)
    }
}
