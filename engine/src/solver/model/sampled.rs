use super::{Model, refutes};
use crate::solver::Work;
use crate::solver::formula::encode::Encoding;
use crate::solver::formula::vectors::Width;
use crate::solver::formula::vectors::derived::Values;
use crate::solver::formula::{Arith, Bool};
use crate::solver::numbers::Rational;
use crate::solver::theory::Outcome;
use num_bigint::BigInt;
use std::rc::Rc;

const TRIALS: usize = 20_000;
const WORK: usize = 4_000_000;
const SEED: u64 = 0x9e37_79b9_7f4a_7c15;
const SMALL: [i64; 14] = [0, 1, -1, 2, -2, 3, 4, 5, 7, 8, 10, 16, 100, 1000];
const SIMPLE: [i64; 7] = [0, 1, -1, 2, -2, 10, -10];
const EDGES: [u32; 4] = [8, 16, 32, 64];

struct Dice(u64);

impl Dice {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound.max(1) as u64) as usize
    }
}

struct Free {
    unknown: usize,
    width: Option<Width>,
}

struct Question {
    numbers: Vec<Free>,
    flags: Vec<usize>,
    pool: Vec<BigInt>,
}

fn constants(formula: &Bool, found: &mut Vec<BigInt>) {
    match formula {
        Bool::Constant(_) | Bool::Flag(_) => {}
        Bool::Not(operand) => constants(operand, found),
        Bool::All(parts) | Bool::Any(parts) => parts.iter().for_each(|part| constants(part, found)),
        Bool::Choice(test, when_true, when_false) => {
            [test, when_true, when_false]
                .into_iter()
                .for_each(|part| constants(part, found));
        }
        Bool::Compared(_, left, right) => {
            constants_of(left, found);
            constants_of(right, found);
        }
    }
}

fn constants_of(arith: &Arith, found: &mut Vec<BigInt>) {
    match arith {
        Arith::Constant(value) if value.is_integer() => found.push(value.numerator().clone()),
        Arith::Constant(_) | Arith::Unknown(_) => {}
        Arith::Negated(operand) => constants_of(operand, found),
        Arith::Sum(left, right) | Arith::Difference(left, right) | Arith::Product(left, right) => {
            constants_of(left, found);
            constants_of(right, found);
        }
        Arith::Choice(test, when_true, when_false) => {
            constants(test, found);
            constants_of(when_true, found);
            constants_of(when_false, found);
        }
    }
}

fn pool(facts: &[Rc<Bool>], asked: &Bool) -> Vec<BigInt> {
    let mut written = Vec::new();
    facts.iter().for_each(|fact| constants(fact, &mut written));
    constants(asked, &mut written);
    let mut pool: Vec<BigInt> = SMALL.into_iter().map(BigInt::from).collect();
    for bits in EDGES {
        let half = BigInt::from(1) << (bits - 1);
        pool.extend([&half - 1, -half.clone(), half.clone(), half * 2 - 1]);
    }
    for value in written {
        pool.extend([&value - 1, &value + 1, -value.clone(), value]);
    }
    pool.sort();
    pool.dedup();
    pool
}

fn named(encoding: &Encoding) -> (Vec<Free>, Vec<usize>) {
    let (mut numbers, mut flags) = (Vec::new(), Vec::new());
    for (id, index) in &encoding.atoms {
        if let Some((unknown, width)) = encoding.vectors.get(id) {
            numbers.push(Free {
                unknown: *unknown,
                width: Some(*width),
            });
        } else if id.starts_with("value:") {
            numbers.push(Free {
                unknown: *index,
                width: None,
            });
        } else {
            flags.push(*index);
        }
    }
    numbers.sort_by_key(|free| free.unknown);
    flags.sort_unstable();
    (numbers, flags)
}

fn question(encoding: &Encoding, facts: &[Rc<Bool>], asked: &Bool) -> Question {
    let (mut numbers, flags) = named(encoding);
    numbers.extend(encoding.literal_unknowns().map(|unknown| Free { unknown, width: None }));
    numbers.sort_by_key(|free| free.unknown);
    Question {
        numbers,
        flags,
        pool: pool(facts, asked),
    }
}

fn picked(dice: &mut Dice, question: &Question, earlier: &[BigInt]) -> BigInt {
    match dice.below(8) {
        0 if !earlier.is_empty() => earlier[dice.below(earlier.len())].clone(),
        1 if !earlier.is_empty() => &earlier[dice.below(earlier.len())] + BigInt::from(dice.below(3)) - 1,
        2 => BigInt::from(dice.below(512)) - 256,
        _ => question.pool[dice.below(question.pool.len())].clone(),
    }
}

fn tried(encoding: &Encoding, question: &Question, dice: &mut Dice) -> Option<Model> {
    let mut numbers = vec![Rational::zero(); encoding.whole.len()];
    let mut flags = vec![false; encoding.flags];
    for flag in &question.flags {
        *flags.get_mut(*flag)? = dice.below(2) == 1;
    }
    let mut earlier = Vec::with_capacity(question.numbers.len());
    for free in &question.numbers {
        let mut value = picked(dice, question, &earlier);
        if let Some(width) = free.width {
            value = width.wrapped(&value);
        }
        earlier.push(value.clone());
        let halved = !encoding.whole[free.unknown] && dice.below(8) == 0;
        numbers[free.unknown] = if halved {
            Rational::new(value * 2 + 1, BigInt::from(2))
        } else {
            Rational::of_integer(value)
        };
    }
    let flag = |flag: usize| flags.get(flag).copied().unwrap_or(false);
    let mut values = Values {
        numbers: &mut numbers,
        flag: &flag,
    };
    encoding.derived.iter().try_for_each(|derived| values.derive(derived))?;
    Some(Model { numbers, flags })
}

pub fn sampled(outcome: Outcome, encoding: &Encoding, facts: &[Rc<Bool>], asked: &Bool) -> Option<Model> {
    if outcome != Outcome::Unknown {
        return None;
    }
    let trials = (WORK / (encoding.whole.len() + facts.len()).max(1)).min(TRIALS);
    let question = question(encoding, facts, asked);
    let mut dice = Dice(SEED);
    (0..trials)
        .filter_map(|_| tried(encoding, &question, &mut dice))
        .find(|model| refutes(model, facts, asked))
}

fn simple_values(width: Option<Width>) -> Vec<BigInt> {
    let small = SIMPLE.into_iter().map(BigInt::from);
    let Some(width) = width else { return small.collect() };
    let half = BigInt::from(1) << (width.bits - 1);
    let edges = [half.clone(), half - 1, BigInt::from(-1)].map(|edge| width.wrapped(&edge));
    small
        .filter(|value| width.wrapped(value) == *value)
        .chain(edges)
        .collect()
}

fn with_value(encoding: &Encoding, model: &Model, unknown: usize, value: &Rational) -> Option<Model> {
    let mut numbers = model.numbers.clone();
    *numbers.get_mut(unknown)? = value.clone();
    let flag = |flag: usize| model.flags.get(flag).copied().unwrap_or(false);
    let mut values = Values {
        numbers: &mut numbers,
        flag: &flag,
    };
    encoding.derived.iter().try_for_each(|derived| values.derive(derived))?;
    Some(Model {
        numbers,
        flags: model.flags.clone(),
    })
}

/// The same counterexample with each named number, in turn, as simple as it can be: the first of a few small values
/// and the ends of its width that still breaks the claim, or the number the search found.
pub fn simplified(encoding: &Encoding, facts: &[Rc<Bool>], asked: &Bool, found: Model, work: &Work) -> Model {
    let (numbers, _) = named(encoding);
    numbers.iter().fold(found, |model, free| {
        let simpler = simple_values(free.width)
            .into_iter()
            .map(Rational::of_integer)
            .take_while(|_| {
                work.charge(encoding.whole.len() + facts.len());
                !work.is_spent()
            })
            .take_while(|value| model.numbers.get(free.unknown) != Some(value))
            .filter_map(|value| with_value(encoding, &model, free.unknown, &value))
            .find(|simpler| refutes(simpler, facts, asked));
        simpler.unwrap_or(model)
    })
}
