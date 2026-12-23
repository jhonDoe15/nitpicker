//! The engine's own solver for `shared/logic`: do the conditions before a test already decide it?
//!
//! It answers what the JavaScript checks ask their solver through `decide`: numbers that are real or whole, sums,
//! products, comparisons, equalities, choices and yes/no unknowns. Every answer is exact: "true" and "false" are
//! proofs, and "open" means a counterexample exists or the step budget ran out.
pub mod cli;
pub mod facts;
pub mod formula;
#[cfg_attr(not(test), allow(dead_code))]
pub mod model;
pub mod numbers;
pub(crate) mod questions;
mod search;
pub mod table;
pub mod theory;

use crate::typescript::rules::logic_terms::Term;
use formula::encode::Encoding;
use formula::lower::{Atom, Definition, Lowering, Nnf};
use formula::vectors::derived::Values;
use formula::{Bool, Refusal};
use model::Model;
use numbers::Rational;
use search::Search;
use std::collections::HashSet;
use std::rc::Rc;
use theory::{Constraint, Linear, Outcome};

const STEP_BUDGET: u64 = 200_000;
const PRODUCT_ROUNDS: usize = 12;
const PRODUCT_BUDGET: u64 = 20_000;
const UNKNOWNS_PER_STEP: usize = 16;
const VECTOR_BUDGET: u64 = 20_000;

/// How far one search for numbers may go. `decide` searches twice for every condition a rule checks; a counterexample
/// is asked once per finding, so it may search longer before it gives up.
#[derive(Clone, Copy)]
struct Limits {
    scale: u64,
    rounds: usize,
}

const DECIDING: Limits = Limits { scale: 1, rounds: PRODUCT_ROUNDS };
/// Three times the rounds: refuting `a * b !== 3` over unsigned 8-bit numbers takes 28 of them, the signed claim 19.
const EXPLAINING: Limits = Limits { scale: 10, rounds: 3 * PRODUCT_ROUNDS };

#[derive(Clone, Copy, Default, Debug)]
pub struct Options {
    pub same_calls: bool,
    pub integers: bool,
    pub non_zero_divisors: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    True,
    False,
    Open,
    Unreachable,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Verdict::True => "true",
            Verdict::False => "false",
            Verdict::Open => "open",
            Verdict::Unreachable => "unreachable",
        }
    }
}

pub struct Budget {
    left: u64,
}

impl Budget {
    pub fn spend(&mut self) -> bool {
        self.left = self.left.saturating_sub(1);
        self.left > 0
    }
}

fn broken(definitions: &[Definition], model: &[Rational], used: &HashSet<usize>) -> Vec<Definition> {
    let mut needed: HashSet<usize> = used.clone();
    for definition in definitions.iter().rev() {
        if needed.contains(&definition.product) {
            needed.insert(definition.left);
        }
    }
    let product = |definition: &Definition| model[definition.left].mul(&model[definition.right]);
    let wrong = |definition: &&Definition| needed.contains(&definition.product) && model[definition.product] != product(definition);
    definitions.iter().filter(wrong).copied().collect()
}

fn holds_with_true_products(
    definitions: &[Definition],
    model: &mut [Rational],
    constraints: &[Constraint],
    apart: &[Linear],
) -> bool {
    for definition in definitions {
        model[definition.product] = model[definition.left].mul(&model[definition.right]);
    }
    let model = &*model;
    let at_model = |form: &Linear| Linear { constant: form.value_at(model), ..Linear::default() };
    let met = |constraint: &Constraint| Constraint { form: at_model(&constraint.form), relation: constraint.relation }.holds_for_constant();
    constraints.iter().all(met) && apart.iter().all(|form| !form.value_at(model).is_zero())
}

type Seen = HashSet<(Definition, Rational, Rational)>;

fn tangents(lowering: &mut Lowering, definition: Definition, point: (Rational, Rational), seen: &mut Seen) -> Vec<Nnf> {
    if seen.insert((definition, point.0.clone(), point.1.clone())) { lowering.tangent_lemmas(definition, &point.0, &point.1) } else { Vec::new() }
}

/// What every product obeys whatever the numbers: its sign, and for whole factors that it is at least as far from zero.
fn standing(lowering: &mut Lowering, seen: &mut Seen) -> Vec<Nnf> {
    let mut lemmas = Vec::new();
    for definition in lowering.definitions.clone() {
        lemmas.extend(lowering.sign_lemmas(definition));
        if lowering.whole[definition.left] && lowering.whole[definition.right] {
            let (zero, one) = (Rational::zero(), Rational::one());
            for point in [(zero.clone(), one.clone()), (zero.clone(), one.neg()), (one.clone(), zero.clone()), (one.neg(), zero)] {
                lemmas.extend(tangents(lowering, definition, point, seen));
            }
        }
    }
    lemmas
}

/// The least and most that the constraints on one unknown alone allow it, where they say.
fn box_of(constraints: &[Constraint], unknown: usize) -> [Option<Rational>; 2] {
    let mut found: [Option<Rational>; 2] = [None, None];
    for constraint in constraints.iter().filter(|constraint| constraint.form.terms.len() == 1) {
        let Some(weight) = constraint.form.terms.get(&unknown) else { continue };
        let limit = constraint.form.constant.neg().div(weight);
        let equal = constraint.relation == theory::Relation::Equal;
        if equal || weight.is_negative() {
            found[0] = Some(found[0].take().map_or(limit.clone(), |least| if least < limit { limit.clone() } else { least }));
        }
        if equal || weight.is_positive() {
            found[1] = Some(found[1].take().map_or(limit.clone(), |most| if limit < most { limit.clone() } else { most }));
        }
    }
    found
}

/// The planes through the corners of the box the factors are held in: a product of two bounded factors lies
/// between them, which no single point's planes say.
fn cornered(lowering: &mut Lowering, definition: Definition, constraints: &[Constraint], seen: &mut Seen) -> Vec<Nnf> {
    let (left, right) = (box_of(constraints, definition.left), box_of(constraints, definition.right));
    let mut lemmas = Vec::new();
    for first in left.iter().flatten() {
        for second in right.iter().flatten() {
            lemmas.extend(tangents(lowering, definition, (first.clone(), second.clone()), seen));
        }
    }
    lemmas
}

/// What rules out the numbers just found for a product that is not the product of its factors.
fn refined(lowering: &mut Lowering, definition: Definition, model: &[Rational], constraints: &[Constraint], seen: &mut Seen) -> Vec<Nnf> {
    let mut lemmas = cornered(lowering, definition, constraints, seen);
    for (factor, other) in [(definition.left, definition.right), (definition.right, definition.left)] {
        if lowering.whole[factor] && model[factor].is_integer() {
            lemmas.push(lowering.value_lemma(definition.product, factor, other, &model[factor]));
        }
    }
    lemmas.extend(tangents(lowering, definition, (model[definition.left].clone(), model[definition.right].clone()), seen));
    lemmas
}

fn evaluated(formula: &Nnf, truth: &dyn Fn(usize) -> bool) -> bool {
    match formula {
        Nnf::Constant(value) => *value,
        Nnf::Fact(atom, holds) => truth(*atom) == *holds,
        Nnf::All(parts) => parts.iter().all(|part| evaluated(part, truth)),
        Nnf::Any(parts) => parts.iter().any(|part| evaluated(part, truth)),
    }
}

/// Whether every formula holds once each unknown a fixed-width operation added, and each product, is recomputed
/// from the values it comes from. Yes/no unknowns keep what the search gave them.
fn holds_when_recomputed(
    encoding: &Encoding,
    lowering: &Lowering,
    model: &mut [Rational],
    assigned: &[Option<bool>],
    roots: &[Nnf],
) -> bool {
    let flag = |flag: usize| lowering.flag_atom(flag).and_then(|atom| assigned[atom]).unwrap_or(false);
    let mut values = Values { numbers: model, flag: &flag };
    if encoding.derived.iter().any(|derived| values.derive(derived).is_none()) {
        return false;
    }
    for definition in &lowering.definitions {
        model[definition.product] = model[definition.left].mul(&model[definition.right]);
    }
    let truth = |atom: usize| match &lowering.atoms[atom] {
        Atom::Flag(_) => assigned[atom].unwrap_or(false),
        Atom::Related(constraint) => {
            let form = Linear { constant: constraint.form.value_at(model), ..Linear::default() };
            Constraint { form, relation: constraint.relation }.holds_for_constant()
        }
    };
    roots.iter().all(|root| evaluated(root, &truth))
}

/// How many steps of a small question one step of this question costs: a search step solves the sums afresh, which
/// takes about the square of the unknowns. Fixed-width questions grow large (bits, laps, quotients), so they start
/// from a smaller budget and weigh their steps; questions without fixed widths keep the plain budget.
fn step_weight(encoding: &Encoding) -> u64 {
    if !encoding.has_vectors() {
        return 1;
    }
    let size = u64::try_from(encoding.whole.len() / UNKNOWNS_PER_STEP).unwrap_or(u64::MAX);
    size.saturating_mul(size).max(1)
}

type Answer = (Outcome, Option<Model>);

fn satisfiable(encoding: &Encoding, facts: &[Rc<Bool>], asked: &Rc<Bool>, holds: bool, limits: Limits) -> Result<Answer, Refusal> {
    let mut lowering = Lowering::new(&encoding.whole);
    let mut roots = Vec::new();
    for fact in facts {
        roots.push(lowering.lowered(fact, true)?);
    }
    roots.push(lowering.lowered(asked, holds)?);
    let weight = step_weight(encoding);
    let base = if encoding.has_vectors() { VECTOR_BUDGET } else { STEP_BUDGET };
    let mut budget = Budget { left: base.saturating_mul(limits.scale) / weight };
    let mut seen = HashSet::new();
    for round in 0..limits.rounds {
        if round == 1 {
            budget.left = budget.left.min(PRODUCT_BUDGET.saturating_mul(limits.scale) / weight);
        }
        let assigned = vec![None; lowering.atoms.len()];
        let (atoms, whole, all) = (&lowering.atoms, &lowering.whole, Rc::new(roots.clone()));
        let mut search = Search { atoms, whole, roots: all, assigned, trail: Vec::new(), budget: &mut budget, model: None };
        let outcome = search.run();
        let Some(model) = search.model.take().filter(|_| outcome == Outcome::Satisfiable) else {
            return Ok((outcome, None));
        };
        let (constraints, apart) = search.numbers();
        let used: HashSet<usize> = constraints.iter().map(|constraint| &constraint.form).chain(&apart).flat_map(|form| form.terms.keys().copied()).collect();
        let wrong = broken(&lowering.definitions, &model, &used);
        let assigned = |flag: usize| lowering.flag_atom(flag).and_then(|atom| search.assigned[atom]);
        let flags = model::flags_of(encoding.flags, &assigned);
        let found = |numbers: Vec<Rational>| Ok((Outcome::Satisfiable, Some(Model { numbers, flags: flags.clone() })));
        if wrong.is_empty() {
            return found(model);
        }
        let mut multiplied = model.clone();
        if holds_with_true_products(&lowering.definitions, &mut multiplied, &constraints, &apart) {
            return found(multiplied);
        }
        let mut recomputed = model.clone();
        if holds_when_recomputed(encoding, &lowering, &mut recomputed, &search.assigned, &roots) {
            return found(recomputed);
        }
        if round == 0 {
            roots.extend(standing(&mut lowering, &mut seen));
        }
        for definition in wrong {
            roots.extend(refined(&mut lowering, definition, &model, &constraints, &mut seen));
        }
    }
    Ok((Outcome::Unknown, None))
}

type Question = (Encoding, Vec<Rc<Bool>>, Rc<Bool>);

fn question(conditions: &[Term], query: &Term, options: Options) -> Result<Question, Refusal> {
    let mut encoding = Encoding::new(options);
    let path = conditions.iter().map(|condition| encoding.truth(condition)).collect::<Result<Vec<Rc<Bool>>, Refusal>>()?;
    let asked = encoding.truth(query)?;
    let facts: Vec<Rc<Bool>> = encoding.distinct_literals().into_iter().chain(encoding.facts.iter().cloned()).chain(path).collect();
    Ok((encoding, facts, asked))
}

fn decided(conditions: &[Term], query: &Term, options: Options) -> Result<Verdict, Refusal> {
    let (encoding, facts, asked) = question(conditions, query, options)?;
    let (can_hold, _) = satisfiable(&encoding, &facts, &asked, true, DECIDING)?;
    let (can_fail, _) = satisfiable(&encoding, &facts, &asked, false, DECIDING)?;
    Ok(match (can_hold, can_fail) {
        (Outcome::Unsatisfiable, Outcome::Unsatisfiable) => Verdict::Unreachable,
        (_, Outcome::Unsatisfiable) => Verdict::True,
        (Outcome::Unsatisfiable, _) => Verdict::False,
        _ => Verdict::Open,
    })
}

/// `decide` of `shared/logic/decide.mts`: what the conditions say about the query.
pub fn decide(conditions: &[Term], query: &Term, options: Options) -> Verdict {
    decided(conditions, query, options).unwrap_or(Verdict::Open)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn counterexample(conditions: &[Term], query: &Term, options: Options) -> Option<String> {
    let (encoding, facts, asked) = question(conditions, query, options).ok()?;
    let (outcome, found) = satisfiable(&encoding, &facts, &asked, false, EXPLAINING).ok()?;
    model::explained(&encoding, &facts, &asked, &found.or_else(|| model::sampled(outcome, &encoding, &facts, &asked))?)
}

#[cfg(test)]
mod replay;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod width_tests;
