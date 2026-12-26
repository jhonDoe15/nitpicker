//! A question written as bits and answered by a yes/no search. The search over sums reads fixed-width numbers as whole
//! numbers in a range, which leaves questions about single bits open; here every number is its bits, and an unknown
//! that has no limits of its own is held between limits, so that numbers can be found but nothing is ruled out.
mod gates;
mod limits;
mod numbers;
mod sat;

use super::formula::Bool;
use super::formula::encode::Encoding;
use super::formula::vectors::derived::Values;
use super::model::{Model, meets};
use super::numbers::Rational;
use super::theory::Outcome;
use num_bigint::BigInt;
use numbers::Circuit;
use sat::Lit;
use std::collections::HashSet;
use std::rc::Rc;

/// How many bits a number without limits of its own may have.
const REACH: usize = 32;

fn number_of(circuit: &Circuit, bits: &[Lit]) -> BigInt {
    let holds = |literal: &Lit| circuit.gates.sat.value(*literal) == Some(true);
    let sign = bits.len() - 1;
    let mut number = if holds(&bits[sign]) {
        -(BigInt::from(1) << sign)
    } else {
        BigInt::from(0)
    };
    for place in (0..sign).filter(|place| holds(&bits[*place])) {
        number += BigInt::from(1) << place;
    }
    number
}

/// The numbers the search found, with every added unknown worked out from them.
fn model_of(circuit: &Circuit, encoding: &Encoding) -> Option<Model> {
    let mut numbers = vec![Rational::zero(); encoding.whole.len()];
    for (unknown, bits) in &circuit.free {
        numbers[*unknown] = Rational::of_integer(number_of(circuit, bits));
    }
    let mut flags = vec![false; encoding.flags];
    for (flag, literal) in &circuit.flags {
        *flags.get_mut(*flag)? = circuit.gates.sat.value(*literal) == Some(true);
    }
    let flag = |flag: usize| flags.get(flag).copied().unwrap_or(false);
    let mut values = Values {
        numbers: &mut numbers,
        flag: &flag,
    };
    encoding.derived.iter().try_for_each(|derived| values.derive(derived))?;
    Some(Model { numbers, flags })
}

type Answer = (Outcome, Option<Model>);

/// The facts and the query (or its negation, when `holds` is false) as bits; nothing when some number in them cannot be.
fn required(
    circuit: &mut Circuit,
    encoding: &Encoding,
    facts: &[Rc<Bool>],
    asked: &Rc<Bool>,
    holds: bool,
) -> Option<()> {
    let implied = encoding
        .following
        .iter()
        .flat_map(|range| &encoding.facts[range.clone()]);
    let following: HashSet<*const Bool> = implied.map(Rc::as_ptr).collect();
    circuit.wired()?;
    for fact in facts.iter().filter(|fact| !following.contains(&Rc::as_ptr(fact))) {
        let literal = circuit.truth(fact)?;
        circuit.gates.sat.require(&[literal]);
    }
    let literal = circuit.truth(asked)?;
    circuit.gates.sat.require(&[if holds { literal } else { !literal }]);
    Some(())
}

/// Whether the facts and the query can all hold whatever the comparisons that bits cannot say come to.
fn ruled_out(encoding: &Encoding, facts: &[Rc<Bool>], asked: &Rc<Bool>, holds: bool, steps: u64) -> Outcome {
    let mut circuit = Circuit::new(encoding, None);
    let is_read = required(&mut circuit, encoding, facts, asked, holds).is_some() && !circuit.gates.is_too_large();
    if is_read && circuit.gates.sat.solved(steps) == Some(false) {
        Outcome::Unsatisfiable
    } else {
        Outcome::Unknown
    }
}

/// What a circuit with every number between limits says; it only finds numbers when it `is_narrowed`.
fn found(
    mut circuit: Circuit,
    encoding: &Encoding,
    facts: &[Rc<Bool>],
    asked: &Rc<Bool>,
    holds: bool,
    steps: u64,
) -> Option<Answer> {
    required(&mut circuit, encoding, facts, asked, holds)?;
    if !circuit.gates.is_too_large() {
        let solved = circuit.gates.sat.solved(steps);
        if solved == Some(false) && !circuit.is_narrowed {
            return Some((Outcome::Unsatisfiable, None));
        }
        let model = model_of(&circuit, encoding).filter(|_| solved == Some(true));
        if let Some(model) = model.filter(|model| meets(model, facts, asked, holds)) {
            return Some((Outcome::Satisfiable, Some(model)));
        }
    }
    (!circuit.is_narrowed).then_some((Outcome::Unknown, None))
}

/// Whether the facts and the query (or its negation, when `holds` is false) can all hold; unknown after `steps`.
pub fn answered(encoding: &Encoding, facts: &[Rc<Bool>], asked: &Rc<Bool>, holds: bool, steps: u64) -> Answer {
    let wide = || Circuit::new(encoding, Some(REACH));
    let look = |circuit| found(circuit, encoding, facts, asked, holds, steps);
    let has_texts = encoding.literal_unknowns().next().is_some();
    let first = if has_texts {
        wide().with_numbered_texts()
    } else {
        wide()
    };
    if let Some(answer) = look(first) {
        return answer;
    }
    let outcome = ruled_out(encoding, facts, asked, holds, steps);
    if outcome == Outcome::Unknown && has_texts {
        return look(wide()).unwrap_or((outcome, None));
    }
    (outcome, None)
}

#[cfg(test)]
mod tests;
