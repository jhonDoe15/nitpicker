//! Follows the open obligations of a body over its flow graph, as sets of states: per obligation type how many are
//! open, whether the path took a checked exception edge, and per type the step that opened the first of those still
//! open. SpotBugs gives up on the whole body, reporting nothing, when a loop opens more on every round, and when a
//! state with something open reaches a loop head that has already seen other states with something open.
use super::super::super::Context;
use super::closing::Closing;
use super::policy::{self, Effect, TYPES, Thrown};
use crate::java::flow::cfg::{Block, Cfg, Exit};
use crate::java::types::model::OBJECT;
use std::collections::BTreeMap;

const KINDS: usize = TYPES.len();

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct State {
    pub open: [u16; KINDS],
    pub exceptional: bool,
    /// The try-with-resources resources declared and not yet closed, as bits of `Closing`.
    pub inside: u16,
}

/// Per type, the step that opened the first obligation still open: how many calls the path made since and before, its
/// rank and its line. Where paths join, the one with the fewest calls since, then before, then the lowest rank, is
/// kept.
pub type Start = (usize, usize, usize, usize);
pub type Starts = [Start; KINDS];

/// The fewest calls a path to here made, and the starts.
#[derive(Clone, Copy)]
pub struct Trail {
    calls: usize,
    pub starts: Starts,
}
type States = BTreeMap<State, Trail>;

const NONE: Start = (usize::MAX, usize::MAX, usize::MAX, usize::MAX);
const CALLS: &[&str] = &[
    "method_invocation",
    "object_creation_expression",
    "explicit_constructor_invocation",
];

fn add(states: &mut States, state: State, trail: Trail) -> bool {
    match states.get_mut(&state) {
        Some(kept) => {
            let mut changed = trail.calls < kept.calls;
            kept.calls = kept.calls.min(trail.calls);
            for (mine, theirs) in kept.starts.iter_mut().zip(trail.starts) {
                if theirs < *mine {
                    *mine = theirs;
                    changed = true;
                }
            }
            changed
        }
        None => {
            states.insert(state, trail);
            true
        }
    }
}

fn settle(state: &mut State, starts: &mut Starts, kinds: &[usize]) {
    for kind in kinds {
        state.open[*kind] = state.open[*kind].saturating_sub(1);
        if state.open[*kind] == 0 {
            starts[*kind] = NONE;
        }
    }
}

/// The handlers a checked exception reaches, and whether every listed type surely stays in the body.
fn handled(context: &Context, block: &Block, thrown: &[String]) -> (Vec<usize>, bool) {
    let under = |name: &str, of: &str| name == of || context.resolver.index.is_subtype(name, of);
    let mut found = Vec::new();
    let mut left: Vec<&String> = thrown.iter().collect();
    for catch in block.catches.iter().flatten() {
        if left.is_empty() {
            break;
        }
        if catch.types.is_empty() {
            found.push(catch.block);
            return (found, true);
        }
        for written in &catch.types {
            let name = context
                .resolver
                .type_node(*written)
                .map_or_else(|| OBJECT.to_string(), |kind| kind.erased().name());
            let known = context.resolver.index.has(&name);
            if !known || left.iter().any(|kind| under(kind, &name) || under(&name, kind)) {
                found.push(catch.block);
            }
            left.retain(|kind| known && !under(kind, &name) && name != "java.lang.Throwable");
        }
    }
    let caught = left.is_empty() && !thrown.is_empty();
    (found, caught)
}

pub struct Outcome {
    /// The states the ways out of the body leave with, with their starts merged as where paths join.
    pub exits: BTreeMap<State, Starts>,
    pub given_up: bool,
}

type Moves = Vec<(usize, State, Trail)>;

struct Walk<'a, 'c, 'g> {
    context: &'a Context<'c>,
    graph: &'a Cfg<'g>,
    ranks: &'a BTreeMap<usize, (usize, usize)>,
    closing: Closing,
    nulls: BTreeMap<usize, Option<(bool, usize)>>,
    normal_ends: Vec<usize>,
    outcome: Outcome,
}

/// The blocks a back edge reaches, from a depth first walk of the normal edges.
fn heads(graph: &Cfg) -> Vec<bool> {
    let successors = |block: usize| -> Vec<usize> {
        match &graph.blocks[block].exit {
            Exit::End => Vec::new(),
            Exit::Jump(to) => vec![*to],
            Exit::Branch(_, holds, fails) => vec![*holds, *fails],
            Exit::Any(all) => all.clone(),
        }
    };
    let mut heads = vec![false; graph.blocks.len()];
    let mut mark = vec![0u8; graph.blocks.len()];
    let mut stack = vec![(0usize, 0usize)];
    mark[0] = 1;
    while let Some((block, index)) = stack.pop() {
        let next = successors(block);
        let Some(to) = next.get(index).copied() else {
            mark[block] = 2;
            continue;
        };
        stack.push((block, index + 1));
        match mark[to] {
            0 => {
                mark[to] = 1;
                stack.push((to, 0));
            }
            1 => heads[to] = true,
            _ => {}
        }
    }
    heads
}

fn holding(state: &State) -> bool {
    state.open.iter().any(|open| *open > 0)
}

/// Whether a state brings counts to a loop head that none of its states has, while some of them hold something.
fn diverges(states: &States, state: &State) -> bool {
    holding(state) && !states.keys().any(|known| known.open == state.open) && states.keys().any(holding)
}

pub fn run(context: &Context, graph: &Cfg, ranks: &BTreeMap<usize, (usize, usize)>, closing: Closing) -> Outcome {
    let effects: BTreeMap<usize, Effect> = graph
        .blocks
        .iter()
        .flat_map(|block| &block.steps)
        .map(|step| (step.id(), policy::effect(context, *step)))
        .collect();
    let limit = effects.values().filter(|effect| effect.opened.is_some()).count() as u16 + 1;
    let normal_ends = graph.returns.iter().copied().chain([graph.end]).collect();
    let heads = heads(graph);
    let mut walk = Walk {
        context,
        graph,
        ranks,
        closing,
        nulls: BTreeMap::new(),
        normal_ends,
        outcome: Outcome {
            exits: BTreeMap::new(),
            given_up: false,
        },
    };
    let mut entry: Vec<States> = vec![States::new(); graph.blocks.len()];
    let mut seen = vec![false; graph.blocks.len()];
    entry[0].insert(
        State {
            open: [0; KINDS],
            exceptional: false,
            inside: 0,
        },
        Trail {
            calls: 0,
            starts: [NONE; KINDS],
        },
    );
    let mut work = vec![0usize];
    while let Some(block) = work.pop() {
        seen[block] = true;
        let mut next: Moves = Vec::new();
        for (state, trail) in entry[block].clone() {
            let Some((state, trail)) = walk.through(&effects, block, (state, trail), &mut next) else {
                continue;
            };
            if state.open.iter().any(|open| *open > limit) {
                walk.outcome.given_up = true;
                return walk.outcome;
            }
            walk.leave(block, (state, trail), &mut next);
        }
        for (to, state, trail) in next {
            if heads[to] && seen[to] && diverges(&entry[to], &state) {
                walk.outcome.given_up = true;
                return walk.outcome;
            }
            if add(&mut entry[to], state, trail) {
                work.push(to);
            }
        }
    }
    walk.outcome
}

impl Walk<'_, '_, '_> {
    /// Moves a state to a block, closing the resources it leaves.
    fn go(&self, to: usize, (mut state, mut trail): (State, Trail), next: &mut Moves) {
        let (kinds, kept) = self.closing.leave(state.inside, Some(to));
        settle(&mut state, &mut trail.starts, &kinds);
        state.inside = kept;
        next.push((to, state, trail));
    }

    fn out(&mut self, (mut state, mut trail): (State, Trail)) {
        let (kinds, _) = self.closing.leave(state.inside, None);
        settle(&mut state, &mut trail.starts, &kinds);
        state.inside = 0;
        let kept = self.outcome.exits.entry(state).or_insert([NONE; KINDS]);
        for (mine, theirs) in kept.iter_mut().zip(trail.starts) {
            *mine = (*mine).min(theirs);
        }
    }

    /// Runs a state through the steps of a block; `None` when an unchecked `throw` ends its path.
    fn through(
        &mut self,
        effects: &BTreeMap<usize, Effect>,
        block: usize,
        (mut state, mut trail): (State, Trail),
        next: &mut Moves,
    ) -> Option<(State, Trail)> {
        let here = &self.graph.blocks[block];
        for step in &here.steps {
            let Some(effect) = effects.get(&step.id()) else {
                continue;
            };
            settle(&mut state, &mut trail.starts, &effect.settled);
            if CALLS.contains(&step.kind()) {
                trail.calls += 1;
                for start in trail.starts.iter_mut().filter(|start| **start != NONE) {
                    start.0 += 1;
                }
            }
            match &effect.thrown {
                Some(Thrown::Unchecked) => return None,
                Some(Thrown::Checked(listed)) => {
                    let (handlers, caught) = if listed.is_empty() {
                        super::super::super::dead::flow::throws::handled(
                            self.context,
                            here,
                            &super::super::super::dead::flow::throws::Thrown::Throw(None),
                        )
                    } else {
                        handled(self.context, here, listed)
                    };
                    let thrown = State {
                        exceptional: true,
                        ..state
                    };
                    for to in handlers {
                        self.go(to, (thrown, trail), next);
                    }
                    if !caught {
                        self.out((thrown, trail));
                    }
                    if step.kind() == "throw_statement" {
                        return None;
                    }
                }
                None => {}
            }
            if let Some(kind) = effect.opened {
                if state.open[kind] == 0 {
                    trail.starts[kind] = self
                        .ranks
                        .get(&step.id())
                        .map_or(NONE, |(line, rank)| (0, trail.calls, *rank, *line));
                }
                state.open[kind] = state.open[kind].saturating_add(1);
            }
            state.inside |= self.closing.opens(*step);
        }
        Some((state, trail))
    }

    fn leave(&mut self, block: usize, (state, trail): (State, Trail), next: &mut Moves) {
        let here = &self.graph.blocks[block];
        match &here.exit {
            Exit::End if self.normal_ends.contains(&block) => self.out((state, trail)),
            Exit::End if state.exceptional => {
                let (handlers, caught) = super::super::super::dead::flow::throws::handled(
                    self.context,
                    here,
                    &super::super::super::dead::flow::throws::Thrown::Throw(None),
                );
                for to in handlers {
                    self.go(to, (state, trail), next);
                }
                if !caught {
                    self.out((state, trail));
                }
            }
            Exit::End => {}
            Exit::Jump(to) => self.go(*to, (state, trail), next),
            Exit::Branch(test, holds, fails) => {
                let null = *self
                    .nulls
                    .entry(test.id())
                    .or_insert_with(|| policy::null_side(self.context, *test));
                for (to, side) in [(*holds, true), (*fails, false)] {
                    let (mut state, mut trail) = (state, trail);
                    if let Some((_, kind)) = null.filter(|(null_holds, _)| *null_holds == side) {
                        settle(&mut state, &mut trail.starts, &[kind]);
                    }
                    self.go(to, (state, trail), next);
                }
            }
            Exit::Any(all) => {
                for to in all {
                    self.go(*to, (state, trail), next);
                }
            }
        }
    }
}
