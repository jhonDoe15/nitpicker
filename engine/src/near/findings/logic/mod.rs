//! Whether two functions decide the same results for every input, which the solver proves.
pub(crate) mod literals;
mod program;
mod terms;

use crate::near::keys::{EXACT, key_of};
use crate::near::tree::{Tree, size_of};
use crate::solver::{Counterexample, Options, counterexample};
use crate::typescript::rules::logic_terms::{Term, is_boolean_valued, key};
use program::{Outcome, Program, fallback_key, outcomes_of, program_of, term};

const MIN_SHARED: usize = 30;
const MAX_OUTCOMES: usize = 12;

/// What groups functions that may decide between the same results.
pub fn logic_key(file: &str, tree: &Tree) -> Option<Vec<String>> {
    if size_of(tree) < MIN_SHARED {
        return None;
    }
    let program = program_of(file, tree);
    let outcomes = outcomes_of(&program, tree)?;
    if outcomes.len() < 2 {
        return None;
    }
    let mut keys: Vec<String> = outcomes.into_iter().map(|outcome| outcome.key).collect();
    keys.sort_by(|left, right| crate::near::tree::compare_text(left, right));
    keys.push(fallback_key(&program, tree));
    Some(keys)
}

fn and(left: Term, right: Term) -> Term {
    term("logical", Some("&&"), vec![left, right])
}

fn or(left: Term, right: Term) -> Term {
    term("logical", Some("||"), vec![left, right])
}

fn not(operand: Term) -> Term {
    term("unary", Some("!"), vec![operand])
}

fn iff(left: &Term, right: &Term) -> Term {
    or(
        and(left.clone(), right.clone()),
        and(not(left.clone()), not(right.clone())),
    )
}

/// The condition under which each result comes about, in the order the results first appear.
fn firing(outcomes: &[Outcome]) -> Vec<(&str, Term)> {
    let mut found: Vec<(&str, Term)> = Vec::new();
    for (at, outcome) in outcomes.iter().enumerate() {
        let fires = outcomes[..at]
            .iter()
            .rev()
            .fold(outcome.condition.clone(), |rest, previous| {
                and(not(previous.condition.clone()), rest)
            });
        match found.iter_mut().find(|(key, _)| *key == outcome.key) {
            Some((_, known)) => *known = or(known.clone(), fires),
            None => found.push((&outcome.key, fires)),
        }
    }
    found
}

fn outcome_checks(left: &[Outcome], right: &[Outcome]) -> Option<Vec<Term>> {
    let (mine, theirs) = (firing(left), firing(right));
    if mine.len() != theirs.len() {
        return None;
    }
    mine.iter()
        .map(|(key, condition)| {
            let (_, other) = theirs.iter().find(|(known, _)| known == key)?;
            Some(iff(condition, other))
        })
        .collect()
}

fn local_checks(left: &Program, right: &Program) -> Option<Vec<Term>> {
    let values = |program: &Program| -> Vec<Option<Term>> {
        let read = |(name, _): &(String, bool)| program.scope.locals.get(name).cloned().flatten();
        program.declared.iter().map(read).collect()
    };
    let (mine, theirs) = (values(left), values(right));
    if mine.len() != theirs.len() || mine.iter().chain(&theirs).any(Option::is_none) {
        return None;
    }
    let differing = mine.into_iter().flatten().zip(theirs.into_iter().flatten());
    let checks = differing
        .filter(|(own, other)| key(own) != key(other))
        .map(|(own, other)| {
            if is_boolean_valued(&own) || is_boolean_valued(&other) {
                iff(&own, &other)
            } else {
                term("binary", Some("==="), vec![own, other])
            }
        });
    Some(checks.collect())
}

struct Facts {
    integral: bool,
    valid: bool,
}

fn facts(node: &Term) -> Facts {
    let children: Vec<Facts> = node.children.iter().map(facts).collect();
    let value = node.value();
    let is_arithmetic = (node.kind == "unary" && value == Some("-"))
        || (node.kind == "binary" && matches!(value, Some("+" | "-" | "*")));
    let integral = match node.kind {
        "literal" => value.is_some_and(|text| {
            let digits = text.strip_prefix('-').unwrap_or(text);
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        }),
        "name" | "member" | "call" | "index" => node.integer,
        "conditional" => children[1].integral && children[2].integral,
        _ => is_arithmetic && children.iter().all(|child| child.integral),
    };
    let numeric = (node.kind == "binary"
        && matches!(value, Some("+" | "-" | "*" | "<" | "<=" | ">" | ">=" | "===" | "!==")))
        || (node.kind == "unary" && value == Some("-"));
    let valid = children.iter().all(|child| child.valid) && (!numeric || children.iter().all(|child| child.integral));
    Facts { integral, valid }
}

/// The return and parameter types, when each parameter has one.
fn signature(tree: &Tree) -> Option<String> {
    let parameters = tree
        .child(1)
        .children
        .iter()
        .map(|parameter| parameter.children.first());
    let types: Option<Vec<String>> = std::iter::once(tree.children.first())
        .chain(parameters)
        .map(|kind| kind.map(|kind| key_of(kind, &EXACT)))
        .collect();
    types.map(|types| types.join("|"))
}

pub struct ProofSide<'t> {
    pub file: &'t str,
    pub tree: &'t Tree,
}

fn checks_of(sides: &[ProofSide; 2]) -> Option<Vec<Term>> {
    let [left, right] = sides;
    let programs = [program_of(left.file, left.tree), program_of(right.file, right.tree)];
    let mine = outcomes_of(&programs[0], left.tree)?;
    let theirs = outcomes_of(&programs[1], right.tree)?;
    let are_short = mine.len() <= MAX_OUTCOMES && theirs.len() <= MAX_OUTCOMES;
    if !are_short || fallback_key(&programs[0], left.tree) != fallback_key(&programs[1], right.tree) {
        return None;
    }
    let mut checks = outcome_checks(&mine, &theirs)?;
    checks.extend(local_checks(&programs[0], &programs[1])?);
    Some(checks)
}

/// Whether the solver proves both functions do the same for every input.
pub fn proves_same(sides: &[ProofSide; 2]) -> bool {
    let are_large = sides.iter().all(|side| size_of(side.tree) >= MIN_SHARED);
    let are_functions = sides.iter().all(|side| side.tree.children.len() >= 3);
    if !are_large || !are_functions {
        return false;
    }
    let mine = signature(sides[0].tree);
    if mine.is_none() || mine != signature(sides[1].tree) {
        return false;
    }
    let Some(checks) = checks_of(sides) else { return false };
    !checks.is_empty()
        && checks.iter().all(|query| {
            let options = Options {
                integers: facts(query).valid,
                ..Options::default()
            };
            counterexample(&[], query, options) == Counterexample::Impossible
        })
}
