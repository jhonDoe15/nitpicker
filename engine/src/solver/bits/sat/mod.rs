//! A yes/no search with clause learning over clauses of literals: what is left of a question once every number in it
//! is written as bits. Every choice follows from the clauses alone, so an answer repeats from run to run.
mod lesson;

use std::collections::BinaryHeap;

/// A variable, or its negation.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Lit(u32);

/// Holds in every assignment: the first variable is set when the search is made.
pub const TRUE: Lit = Lit(0);
pub const FALSE: Lit = Lit(1);

const FIRST_REDUCTION: usize = 2_000;
const RESTART_UNIT: u64 = 100;

impl Lit {
    fn variable(self) -> usize {
        (self.0 >> 1) as usize
    }

    fn slot(self) -> usize {
        self.0 as usize
    }

    pub fn given(self, holds: bool) -> Lit {
        if holds { self } else { !self }
    }
}

impl std::ops::Not for Lit {
    type Output = Lit;

    fn not(self) -> Lit {
        Lit(self.0 ^ 1)
    }
}

struct Clause {
    literals: Vec<Lit>,
    learned: bool,
}

/// A clause to look at when a literal becomes false, and another of its literals that may already satisfy it.
#[derive(Clone, Copy)]
struct Watch {
    clause: usize,
    other: Lit,
}

pub struct Sat {
    clauses: Vec<Clause>,
    watches: Vec<Vec<Watch>>,
    values: Vec<Option<bool>>,
    saved: Vec<bool>,
    levels: Vec<usize>,
    reasons: Vec<Option<usize>>,
    bumped: Vec<u64>,
    bumps: u64,
    order: BinaryHeap<(u64, usize)>,
    trail: Vec<Lit>,
    starts: Vec<usize>,
    followed: usize,
    learned: usize,
    kept_learned: usize,
    contradicted: bool,
}

/// How many of the steps a search may take are left; a step looks at one clause.
struct Steps(u64);

impl Sat {
    pub fn new() -> Sat {
        let mut sat = Sat {
            clauses: Vec::new(),
            watches: Vec::new(),
            values: Vec::new(),
            saved: Vec::new(),
            levels: Vec::new(),
            reasons: Vec::new(),
            bumped: Vec::new(),
            bumps: 0,
            order: BinaryHeap::new(),
            trail: Vec::new(),
            starts: Vec::new(),
            followed: 0,
            learned: 0,
            kept_learned: FIRST_REDUCTION,
            contradicted: false,
        };
        let first = sat.variable();
        sat.require(&[first]);
        sat
    }

    pub fn variable(&mut self) -> Lit {
        let made = self.values.len();
        self.watches.extend([Vec::new(), Vec::new()]);
        self.values.push(None);
        self.saved.push(false);
        self.levels.push(0);
        self.reasons.push(None);
        self.bumped.push(0);
        self.order.push((0, made));
        Lit(u32::try_from(made * 2).expect("fewer than two billion variables"))
    }

    pub fn size(&self) -> usize {
        self.values.len()
    }

    pub fn value(&self, literal: Lit) -> Option<bool> {
        self.values[literal.variable()].map(|holds| holds == (literal.0 & 1 == 0))
    }

    /// Adds a clause: one of its literals has to hold. Only before a search.
    pub fn require(&mut self, literals: &[Lit]) {
        let open = literals
            .iter()
            .copied()
            .filter(|literal| self.value(*literal) != Some(false));
        let mut kept: Vec<Lit> = open.collect();
        kept.sort_unstable();
        kept.dedup();
        let holds = kept.iter().any(|literal| self.value(*literal) == Some(true));
        let settled = holds || kept.windows(2).any(|pair| pair[0] == !pair[1]);
        match kept.as_slice() {
            _ if settled => {}
            [] => self.contradicted = true,
            [single] => self.assign(*single, None),
            _ => {
                self.attach(Clause {
                    literals: kept,
                    learned: false,
                });
            }
        }
    }

    fn attach(&mut self, clause: Clause) -> usize {
        let index = self.clauses.len();
        self.watch(index, &clause);
        self.clauses.push(clause);
        index
    }

    fn watch(&mut self, index: usize, clause: &Clause) {
        let (first, second) = (clause.literals[0], clause.literals[1]);
        self.watches[first.slot()].push(Watch {
            clause: index,
            other: second,
        });
        self.watches[second.slot()].push(Watch {
            clause: index,
            other: first,
        });
    }

    fn assign(&mut self, literal: Lit, reason: Option<usize>) {
        let variable = literal.variable();
        self.values[variable] = Some(literal.0 & 1 == 0);
        self.levels[variable] = self.starts.len();
        self.reasons[variable] = reason;
        self.trail.push(literal);
    }

    /// Follows every clause left with one literal, and gives a clause that has none left.
    fn propagated(&mut self, steps: &mut Steps) -> Option<usize> {
        while let Some(literal) = self.trail.get(self.followed).copied() {
            self.followed += 1;
            let falsified = !literal;
            let mut watching = std::mem::take(&mut self.watches[falsified.slot()]);
            steps.0 = steps.0.saturating_sub(watching.len() as u64 + 1);
            let mut broken = None;
            watching.retain_mut(|watch| broken.is_some() || self.still_watched(falsified, watch, &mut broken));
            self.watches[falsified.slot()] = watching;
            if broken.is_some() {
                return broken;
            }
        }
        None
    }

    fn still_watched(&mut self, falsified: Lit, watch: &mut Watch, broken: &mut Option<usize>) -> bool {
        if self.value(watch.other) == Some(true) {
            return true;
        }
        let literals = &mut self.clauses[watch.clause].literals;
        if literals[0] == falsified {
            literals.swap(0, 1);
        }
        let first = literals[0];
        watch.other = first;
        if self.value(first) == Some(true) {
            return true;
        }
        let rest = self.clauses[watch.clause].literals.iter().skip(2);
        let free = rest.copied().position(|literal| self.value(literal) != Some(false));
        if let Some(place) = free {
            let literals = &mut self.clauses[watch.clause].literals;
            literals.swap(1, place + 2);
            let next = literals[1];
            self.watches[next.slot()].push(*watch);
            return false;
        }
        if self.value(first) == Some(false) {
            *broken = Some(watch.clause);
        } else {
            self.assign(first, Some(watch.clause));
        }
        true
    }

    fn bump(&mut self, variable: usize) {
        self.bumps += 1;
        self.bumped[variable] = self.bumps;
        self.order.push((self.bumps, variable));
    }

    fn back_to(&mut self, level: usize) {
        let Some(start) = self.starts.get(level).copied() else {
            return;
        };
        for literal in self.trail.split_off(start) {
            let variable = literal.variable();
            self.saved[variable] = literal.0 & 1 == 0;
            self.values[variable] = None;
            self.order.push((self.bumped[variable], variable));
        }
        self.starts.truncate(level);
        self.followed = start;
    }

    fn learn(&mut self, lesson: Vec<Lit>) {
        let newest = lesson[0];
        let reason = (lesson.len() > 1).then(|| {
            self.learned += 1;
            self.attach(Clause {
                literals: lesson,
                learned: true,
            })
        });
        self.assign(newest, reason);
    }

    /// Forgets the longer half of what was learned. Only with no choice made, where no reason is ever read.
    fn reduce(&mut self) {
        self.kept_learned += FIRST_REDUCTION / 2;
        let learned = self.clauses.iter().filter(|clause| clause.learned);
        let mut lengths: Vec<usize> = learned.map(|clause| clause.literals.len()).collect();
        lengths.sort_unstable();
        let longest = lengths[lengths.len() / 2].max(2);
        self.clauses
            .retain(|clause| !clause.learned || clause.literals.len() <= longest);
        self.learned = self.clauses.iter().filter(|clause| clause.learned).count();
        self.watches.iter_mut().for_each(Vec::clear);
        let clauses = std::mem::take(&mut self.clauses);
        clauses
            .iter()
            .enumerate()
            .for_each(|(index, clause)| self.watch(index, clause));
        self.clauses = clauses;
        self.followed = 0;
    }

    fn choice(&mut self) -> Option<Lit> {
        while let Some((bumped, variable)) = self.order.pop() {
            if self.values[variable].is_none() && self.bumped[variable] == bumped {
                return Some(Lit(variable as u32 * 2 + u32::from(!self.saved[variable])));
            }
        }
        None
    }

    /// Whether the clauses can all hold; nothing when `steps` run out. `value` then reads the assignment found.
    pub fn solved(&mut self, steps: u64) -> Option<bool> {
        let mut steps = Steps(steps);
        let (mut conflicts, mut run) = (0u64, 1u64);
        while !self.contradicted {
            if let Some(broken) = self.propagated(&mut steps) {
                if self.starts.is_empty() {
                    self.contradicted = true;
                    break;
                }
                let (lesson, level) = self.lesson(broken);
                self.back_to(level);
                self.learn(lesson);
                conflicts += 1;
                continue;
            }
            if steps.0 == 0 {
                return None;
            }
            if conflicts >= RESTART_UNIT * (run & run.wrapping_neg()) {
                (conflicts, run) = (0, run + 1);
                self.back_to(0);
                if self.learned > self.kept_learned {
                    self.reduce();
                    continue;
                }
            }
            let Some(choice) = self.choice() else { return Some(true) };
            self.starts.push(self.trail.len());
            self.assign(choice, None);
        }
        Some(false)
    }
}
