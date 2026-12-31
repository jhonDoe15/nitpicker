//! `shared/logic/shorter/find-shorter.mts`: the shortest exactly equivalent skeleton, found one step at a time, with
//! the reason for every step.
use super::candidates::{Candidate, Guard, Step, candidates_of};
use super::guards::{GuardOptions, guarded_leaves};
use super::render::render_texts;
use super::skeleton::{Op, Skeleton, leaves_of, skeleton_key, term_of};
use crate::solver::facts::needs_values;
use crate::solver::formula::bounds_of;
use crate::solver::table::decide_by_truth_table;
use crate::solver::{Options, Verdict, decide};
use crate::typescript::rules::logic_terms::{Term, any_node, key, logical, not};
use std::collections::HashMap;

const MAX_ROUNDS: usize = 8;
const UNIT_SOLVER_CALLS: usize = 300;

pub struct Found {
    pub form: String,
    pub reasons: Vec<String>,
    pub skeleton: Skeleton,
}

/// The solver calls one search may make (`solverBudget`); an answer already given costs nothing again.
struct Solver {
    left: usize,
    answers: HashMap<String, Verdict>,
}

impl Solver {
    fn decide(&mut self, conditions: &[Term], query: &Term) -> Verdict {
        let id = conditions
            .iter()
            .chain([query])
            .map(key)
            .collect::<Vec<String>>()
            .join("\n");
        if let Some(known) = self.answers.get(&id) {
            return *known;
        }
        if self.left == 0 {
            return Verdict::Open;
        }
        self.left -= 1;
        let verdict = decide(conditions, query, Options::default());
        self.answers.insert(id, verdict);
        verdict
    }

    /// `solveFacts`: the truth table first, the solver only when values matter.
    fn solve_facts(&mut self, conditions: &[Term], query: &Term) -> Verdict {
        let quick = decide_by_truth_table(conditions, query);
        if let Some(settled) = quick.filter(|verdict| *verdict != Verdict::Open) {
            return settled;
        }
        let numbers = |node: &Term| bounds_of(node).is_some() || has_exact_arithmetic(node);
        let asks = quick.is_none()
            || needs_values(conditions, query)
            || conditions.iter().chain([query]).any(|term| any_node(term, &numbers));
        if asks {
            self.decide(conditions, query)
        } else {
            Verdict::Open
        }
    }
}

fn has_exact_arithmetic(node: &Term) -> bool {
    matches!(node.kind, "binary" | "unary")
        && matches!(node.value(), Some("+" | "-" | "*"))
        && node.children.iter().any(|child| child.integer)
}

fn same_answer(first: Term, second: Term) -> Term {
    let both = logical(Some("&&"), vec![first.clone(), second.clone()]);
    let neither = logical(Some("&&"), vec![not(first), not(second)]);
    logical(Some("||"), vec![both, neither])
}

fn chain_of(site: &Skeleton) -> (Op, &[Skeleton]) {
    match site {
        Skeleton::Chain(op, kids) => (*op, kids),
        _ => panic!("a chain site"),
    }
}

fn decided_by_earlier(site: &Skeleton, index: usize, solver: &mut Solver) -> bool {
    let (op, kids) = chain_of(site);
    let facts: Vec<Term> = kids[..index]
        .iter()
        .map(|kid| if op == Op::And { term_of(kid) } else { not(term_of(kid)) })
        .collect();
    let verdict = solver.solve_facts(&facts, &term_of(&kids[index]));
    verdict == if op == Op::And { Verdict::True } else { Verdict::False }
}

fn first_equivalent(current: &Skeleton, guard: &Guard, (solver, linked): (&mut Solver, bool)) -> Option<Candidate> {
    let size = leaves_of(current).len();
    let candidates: Vec<Candidate> = candidates_of(current, guard)
        .into_iter()
        .filter(|candidate| candidate.size < size)
        .collect();
    let mut tried: std::collections::HashSet<String> = std::collections::HashSet::new();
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
            || (linked && solver.decide(&[], &query) == Verdict::True)
    })
}

fn implying_operand(site: &Skeleton, index: usize, solver: &mut Solver) -> Box<dyn Fn(&str) -> String> {
    let (op, kids) = chain_of(site);
    let dropped = term_of(&kids[index]);
    let operator = op.operator();
    for kid in &kids[index + 1..] {
        let term = term_of(kid);
        let implies = if op == Op::And {
            solver.solve_facts(&[term], &dropped)
        } else {
            solver.solve_facts(std::slice::from_ref(&dropped), &term)
        };
        if implies == Verdict::True {
            let text = render_texts(kid);
            return if op == Op::And {
                Box::new(move |subject| format!("`{text}` later in the same `{operator}` implies {subject}"))
            } else {
                Box::new(move |subject| format!("{subject} implies `{text}` later in the same `{operator}`"))
            };
        }
    }
    Box::new(move |subject| format!("the other operands of the `{operator}` already cover {subject}"))
}

fn reason_for(candidate: &Candidate, solver: &mut Solver) -> (Box<dyn Fn(&str) -> String>, Option<String>) {
    let (op, kids) = chain_of(&candidate.site);
    match candidate.step {
        Step::Delete { index } => (
            implying_operand(&candidate.site, index, solver),
            Some(format!("`{}`", render_texts(&kids[index]))),
        ),
        Step::Merge { first, second } => {
            let merged = format!(
                "`{}` and `{}` of the same `{}` merge into one",
                render_texts(&kids[first]),
                render_texts(&kids[second]),
                op.operator()
            );
            (Box::new(move |_| merged.clone()), None)
        }
    }
}

/// `findShorter`: none when the guard refuses the condition or no step keeps its answer.
pub fn find_shorter(skeleton: &Skeleton, options: &GuardOptions) -> Option<Found> {
    let guard = guarded_leaves(skeleton, options)?;
    let mut solver = Solver {
        left: UNIT_SOLVER_CALLS,
        answers: HashMap::new(),
    };
    let linked = needs_values::<Term>(&[], &term_of(skeleton));
    let mut steps: Vec<Candidate> = Vec::new();
    let mut current = skeleton.clone();
    while steps.len() < MAX_ROUNDS {
        let Some(step) = first_equivalent(&current, &guard, (&mut solver, linked)) else {
            break;
        };
        current = step.result.clone();
        steps.push(step);
    }
    if steps.is_empty() {
        return None;
    }
    let whys: Vec<_> = steps.iter().map(|step| reason_for(step, &mut solver)).collect();
    let is_ambiguous = whys.len() > 1;
    let reasons = whys
        .iter()
        .map(|(why, dropped)| why(dropped.as_deref().filter(|_| is_ambiguous).unwrap_or("it")))
        .collect();
    Some(Found {
        form: render_texts(&current),
        reasons,
        skeleton: current,
    })
}
