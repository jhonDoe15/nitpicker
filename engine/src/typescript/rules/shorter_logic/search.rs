//! The shortest exactly equivalent skeleton, found one step at a time, with the reason for every step.
use super::candidates::{Candidate, Guard, Step, candidates_of};
use super::guards::{GuardOptions, guarded_leaves};
use super::render::{Style, render_texts};
use super::skeleton::{Op, Skeleton, leaves_of, skeleton_key, term_of};
use crate::solver::Verdict;
use crate::solver::asked::Asked;
use crate::solver::facts::needs_values;
use crate::solver::table::decide_by_truth_table;
use crate::typescript::rules::logic_terms::{Term, not, same_answer};
use std::collections::HashSet;

const MAX_ROUNDS: usize = 8;

pub struct Found {
    pub form: String,
    pub reasons: Vec<String>,
    pub skeleton: Skeleton,
}

fn chain_of(site: &Skeleton) -> (Op, &[Skeleton]) {
    match site {
        Skeleton::Chain(op, kids) => (*op, kids),
        _ => panic!("a chain site"),
    }
}

fn decided_by_earlier(site: &Skeleton, index: usize, solver: &mut Asked) -> bool {
    let (op, kids) = chain_of(site);
    let facts: Vec<Term> = kids[..index]
        .iter()
        .map(|kid| if op == Op::And { term_of(kid) } else { not(term_of(kid)) })
        .collect();
    let verdict = solver.solve(&facts, &term_of(&kids[index]));
    verdict == if op == Op::And { Verdict::True } else { Verdict::False }
}

fn first_equivalent(current: &Skeleton, guard: &Guard, (solver, linked): (&mut Asked, bool)) -> Option<Candidate> {
    let size = leaves_of(current).len();
    let candidates: Vec<Candidate> = candidates_of(current, guard)
        .into_iter()
        .filter(|candidate| candidate.size < size)
        .collect();
    let mut tried: HashSet<String> = HashSet::new();
    for candidate in &candidates {
        if let Step::Delete { index } = candidate.step
            && index > 0
            && decided_by_earlier(&candidate.site, index, solver)
        {
            tried.insert(skeleton_key(&candidate.result));
        }
    }
    let before = term_of(current);
    candidates.into_iter().find(|candidate| {
        if !tried.insert(skeleton_key(&candidate.result)) {
            return false;
        }
        let query = same_answer(before.clone(), term_of(&candidate.result));
        decide_by_truth_table::<Term>(&[], &query) == Some(Verdict::True)
            || (linked && solver.decide::<Term>(&[], &query) == Verdict::True)
    })
}

fn implying_operand(
    site: &Skeleton,
    index: usize,
    (solver, style): (&mut Asked, Style),
) -> Box<dyn Fn(&str) -> String> {
    let (op, kids) = chain_of(site);
    let dropped = term_of(&kids[index]);
    let operator = style.operator(op);
    for kid in &kids[index + 1..] {
        let term = term_of(kid);
        let implies = if op == Op::And {
            solver.solve(&[term], &dropped)
        } else {
            solver.solve(std::slice::from_ref(&dropped), &term)
        };
        if implies == Verdict::True {
            let text = render_texts(kid, style);
            return if op == Op::And {
                Box::new(move |subject| format!("`{text}` later in the same `{operator}` implies {subject}"))
            } else {
                Box::new(move |subject| format!("{subject} implies `{text}` later in the same `{operator}`"))
            };
        }
    }
    Box::new(move |subject| format!("the other operands of the `{operator}` already cover {subject}"))
}

fn reason_for(
    candidate: &Candidate,
    solver: &mut Asked,
    style: Style,
) -> (Box<dyn Fn(&str) -> String>, Option<String>) {
    let (op, kids) = chain_of(&candidate.site);
    match candidate.step {
        Step::Delete { index } => (
            implying_operand(&candidate.site, index, (solver, style)),
            Some(format!("`{}`", render_texts(&kids[index], style))),
        ),
        Step::Merge { first, second } => {
            let merged = format!(
                "`{}` and `{}` of the same `{}` merge into one",
                render_texts(&kids[first], style),
                render_texts(&kids[second], style),
                style.operator(op)
            );
            (Box::new(move |_| merged.clone()), None)
        }
    }
}

/// None when the guard refuses the condition or no step keeps its answer.
pub fn find_shorter(
    skeleton: &Skeleton,
    options: &GuardOptions,
    (solver, style): (&mut Asked, Style),
) -> Option<Found> {
    let guard = guarded_leaves(skeleton, options)?;
    let linked = needs_values::<Term>(&[], &term_of(skeleton));
    let mut steps: Vec<Candidate> = Vec::new();
    let mut current = skeleton.clone();
    while steps.len() < MAX_ROUNDS {
        let Some(step) = first_equivalent(&current, &guard, (solver, linked)) else {
            break;
        };
        current = step.result.clone();
        steps.push(step);
    }
    if steps.is_empty() {
        return None;
    }
    let whys: Vec<_> = steps.iter().map(|step| reason_for(step, solver, style)).collect();
    let is_ambiguous = whys.len() > 1;
    let reasons = whys
        .iter()
        .map(|(why, dropped)| why(dropped.as_deref().filter(|_| is_ambiguous).unwrap_or("it")))
        .collect();
    Some(Found {
        form: render_texts(&current, style),
        reasons,
        skeleton: current,
    })
}
