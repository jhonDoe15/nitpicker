//! The engine's own solver for `shared/logic`: do the conditions before a test already decide it?
//!
//! It answers what the JavaScript checks ask their solver through `decide` and
//! `counterexample`: numbers that are real or whole, sums,
//! products, comparisons, equalities, choices and yes/no unknowns. Every answer is exact: "true" and "false" are
//! proofs, and "open" means a counterexample exists or the step budget ran out.
pub mod asked;
mod bits;
pub mod cli;
pub mod facts;
pub mod formula;
mod lemmas;
pub mod model;
pub mod numbers;
pub(crate) mod questions;
mod search;
pub mod table;
pub mod theory;
mod work;

use crate::typescript::rules::logic_terms::Term;
use formula::encode::Encoding;
use formula::lower::{Atom, Definition, Lowering, Nnf};
use formula::vectors::derived::Values;
use formula::vectors::repeated::{agreements, pairs_of};
use formula::{Bool, Refusal};
use lemmas::{agreeing, refined, standing};
use model::Model;
use numbers::Rational;
use search::Search;
use std::collections::HashSet;
use std::rc::Rc;
use theory::{Constraint, Linear, Outcome};
use work::{Budget, WORK_LIMIT, Work, parts_within};

const STEP_BUDGET: u64 = 200_000;
const PRODUCT_ROUNDS: usize = 12;
const PRODUCT_BUDGET: u64 = 20_000;
const UNKNOWNS_PER_STEP: usize = 16;
const VECTOR_BUDGET: u64 = 20_000;
const BIT_STEPS: u64 = 3_000_000;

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

/// What a search for numbers that break a claim came to: the numbers as text, a proof that there are none, or neither.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Counterexample {
    Found(String),
    Impossible,
    Unsettled,
}

fn broken(definitions: &[Definition], model: &[Rational], used: &HashSet<usize>) -> Vec<Definition> {
    let mut needed: HashSet<usize> = used.clone();
    for definition in definitions.iter().rev() {
        if needed.contains(&definition.product) {
            needed.insert(definition.left);
        }
    }
    let product = |definition: &Definition| model[definition.left].mul(&model[definition.right]);
    let wrong = |definition: &&Definition| {
        needed.contains(&definition.product) && model[definition.product] != product(definition)
    };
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
    let at_model = |form: &Linear| Linear {
        constant: form.value_at(model),
        ..Linear::default()
    };
    let met = |constraint: &Constraint| {
        Constraint {
            form: at_model(&constraint.form),
            relation: constraint.relation,
        }
        .holds_for_constant()
    };
    constraints.iter().all(met) && apart.iter().all(|form| !form.value_at(model).is_zero())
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
    let flag = |flag: usize| {
        lowering
            .flag_atom(flag)
            .and_then(|atom| assigned[atom])
            .unwrap_or(false)
    };
    let mut values = Values {
        numbers: model,
        flag: &flag,
    };
    if encoding.derived.iter().any(|derived| values.derive(derived).is_none()) {
        return false;
    }
    for definition in &lowering.definitions {
        model[definition.product] = model[definition.left].mul(&model[definition.right]);
    }
    let truth = |atom: usize| match &lowering.atoms[atom] {
        Atom::Flag(_) => assigned[atom].unwrap_or(false),
        Atom::Related(constraint) => {
            let form = Linear {
                constant: constraint.form.value_at(model),
                ..Linear::default()
            };
            Constraint {
                form,
                relation: constraint.relation,
            }
            .holds_for_constant()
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

fn by_sums(
    encoding: &Encoding,
    facts: &[Rc<Bool>],
    asked: &Rc<Bool>,
    holds: bool,
    work: &Work,
) -> Result<Answer, Refusal> {
    let mut lowering = Lowering::new(&encoding.whole, work);
    let mut roots = Vec::new();
    for fact in facts {
        roots.push(lowering.lowered(fact, true)?);
    }
    roots.push(lowering.lowered(asked, holds)?);
    let weight = step_weight(encoding);
    let base = if encoding.has_vectors() {
        VECTOR_BUDGET
    } else {
        STEP_BUDGET
    };
    let mut budget = Budget {
        left: base / weight,
        work,
    };
    let mut seen = HashSet::new();
    for round in 0..PRODUCT_ROUNDS {
        if round == 1 {
            budget.left = budget.left.min(PRODUCT_BUDGET / weight);
        }
        let assigned = vec![None; lowering.atoms.len()];
        let (atoms, whole, all) = (&lowering.atoms, &lowering.whole, Rc::new(roots.clone()));
        let mut search = Search {
            atoms,
            whole,
            roots: all,
            assigned,
            trail: Vec::new(),
            budget: &mut budget,
            model: None,
        };
        let outcome = search.run();
        let Some(model) = search.model.take().filter(|_| outcome == Outcome::Satisfiable) else {
            return Ok((outcome, None));
        };
        let (constraints, apart) = search.numbers();
        let used: HashSet<usize> = constraints
            .iter()
            .map(|constraint| &constraint.form)
            .chain(&apart)
            .flat_map(|form| form.terms.keys().copied())
            .collect();
        let wrong = broken(&lowering.definitions, &model, &used);
        let assigned = |flag: usize| lowering.flag_atom(flag).and_then(|atom| search.assigned[atom]);
        let flags = model::flags_of(encoding.flags, &assigned);
        let found = |numbers: Vec<Rational>| {
            Ok((
                Outcome::Satisfiable,
                Some(Model {
                    numbers,
                    flags: flags.clone(),
                }),
            ))
        };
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
        } else if !encoding.has_vectors() {
            roots.extend(agreeing(&mut lowering, &model));
        }
        for definition in wrong {
            roots.extend(refined(&mut lowering, definition, &model, &constraints, &mut seen));
        }
    }
    Ok((Outcome::Unknown, None))
}

/// Questions about fixed-width numbers are read as bits first, which answers most of them and fast; the search over
/// sums takes what is left, and every question without them. That equal operands give equal results follows from the
/// other facts, so it is said to the bits alone, and they are asked again without it where it leads them astray.
fn satisfiable(
    encoding: &Encoding,
    facts: &[Rc<Bool>],
    asked: &Rc<Bool>,
    holds: bool,
    work: &Work,
) -> Result<Answer, Refusal> {
    let agreements = agreements(&encoding.operations);
    let every: Vec<Rc<Bool>> = agreements.iter().chain(facts).cloned().collect();
    let readings = if agreements.is_empty() {
        vec![facts]
    } else {
        vec![&every[..], facts]
    };
    for reading in readings.into_iter().filter(|_| encoding.has_vectors()) {
        let answer = bits::answered(encoding, reading, asked, holds, BIT_STEPS);
        if answer.0 != Outcome::Unknown {
            return Ok(answer);
        }
    }
    by_sums(encoding, facts, asked, holds, work)
}

type Question = (Encoding, Vec<Rc<Bool>>, Rc<Bool>);

fn question(conditions: &[Term], query: &Term, options: Options, work: &Work) -> Result<Question, Refusal> {
    let asked_about = conditions.iter().chain([query]);
    work.charge_terms(asked_about.map(|term| parts_within(term).1).sum());
    if work.is_spent() {
        return Err(Refusal::TooMuchWork);
    }
    let mut encoding = Encoding::new(options);
    let path = conditions
        .iter()
        .map(|condition| encoding.truth(condition))
        .collect::<Result<Vec<Rc<Bool>>, Refusal>>()?;
    let asked = encoding.truth(query)?;
    work.charge_terms(encoding.pairs_of_literals().count() + pairs_of(&encoding.operations));
    if work.is_spent() {
        return Err(Refusal::TooMuchWork);
    }
    let facts: Vec<Rc<Bool>> = encoding
        .distinct_literals()
        .into_iter()
        .chain(encoding.facts.iter().cloned())
        .chain(path)
        .collect();
    Ok((encoding, facts, asked))
}

fn decided(conditions: &[Term], query: &Term, options: Options) -> Result<Verdict, Refusal> {
    let work = Work::new(WORK_LIMIT);
    let (encoding, facts, asked) = question(conditions, query, options, &work)?;
    let (can_hold, _) = satisfiable(&encoding, &facts, &asked, true, &work)?;
    let (can_fail, _) = satisfiable(&encoding, &facts, &asked, false, &work)?;
    Ok(match (can_hold, can_fail) {
        (Outcome::Unsatisfiable, Outcome::Unsatisfiable) => Verdict::Unreachable,
        (_, Outcome::Unsatisfiable) => Verdict::True,
        (Outcome::Unsatisfiable, _) => Verdict::False,
        _ => Verdict::Open,
    })
}

/// What the conditions say about the query.
pub fn decide(conditions: &[Term], query: &Term, options: Options) -> Verdict {
    decided(conditions, query, options).unwrap_or(Verdict::Open)
}

/// Whether the query holds wherever the conditions do. It works out no values for a query that does not.
pub fn proves(conditions: &[Term], query: &Term, options: Options) -> bool {
    let work = Work::new(WORK_LIMIT);
    let outcome = question(conditions, query, options, &work)
        .and_then(|(encoding, facts, asked)| satisfiable(&encoding, &facts, &asked, false, &work));
    matches!(outcome, Ok((Outcome::Unsatisfiable, _)))
}

fn explained(conditions: &[Term], query: &Term, options: Options) -> Result<Counterexample, Refusal> {
    let work = Work::new(WORK_LIMIT);
    let (encoding, facts, asked) = question(conditions, query, options, &work)?;
    let (outcome, found) = satisfiable(&encoding, &facts, &asked, false, &work)?;
    if outcome == Outcome::Unsatisfiable {
        return Ok(Counterexample::Impossible);
    }
    let text = found
        .or_else(|| model::sampled(outcome, &encoding, &facts, &asked))
        .map(|model| model::simplified(&encoding, &facts, &asked, model, &work))
        .and_then(|model| model::explained(&encoding, &facts, &asked, &model));
    Ok(text.map_or(Counterexample::Unsettled, Counterexample::Found))
}

/// Values for which the conditions hold and the query does not.
pub fn counterexample(conditions: &[Term], query: &Term, options: Options) -> Counterexample {
    explained(conditions, query, options).unwrap_or(Counterexample::Unsettled)
}

#[cfg(test)]
mod replay;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod width_tests;
