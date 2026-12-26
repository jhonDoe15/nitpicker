//! The order in which an analysis works on the blocks of a flow graph until what is known at each no longer changes.
use std::collections::VecDeque;

/// What is known at the start of each block, and the blocks to work on again.
pub struct Worklist<S> {
    pub inputs: Vec<Option<S>>,
    queued: Vec<bool>,
    queue: VecDeque<usize>,
    /// Adds a store to what is known at a block, and says whether that changed it.
    join: fn(&mut Option<S>, &S) -> bool,
    rounds: usize,
}

impl<S: Clone> Worklist<S> {
    pub fn from_start(start: S, count: usize, join: fn(&mut Option<S>, &S) -> bool) -> Self {
        let mut work = Self {
            inputs: vec![None; count],
            queued: vec![false; count],
            queue: VecDeque::new(),
            join,
            rounds: 200 * count + 1000,
        };
        work.reach(0, &start);
        work
    }

    /// The next block to work on with what is known at its start.
    pub fn next(&mut self) -> Option<(usize, S)> {
        while !self.is_given_up() {
            let block = self.queue.pop_front()?;
            self.queued[block] = false;
            self.rounds -= 1;
            if let Some(store) = &self.inputs[block] {
                return Some((block, store.clone()));
            }
        }
        None
    }

    /// Whether blocks were left after far more rounds than a graph of this size needs.
    pub fn is_given_up(&self) -> bool {
        self.rounds == 0 && !self.queue.is_empty()
    }

    pub fn reach(&mut self, to: usize, store: &S) {
        if (self.join)(&mut self.inputs[to], store) && !self.queued[to] {
            self.queued[to] = true;
            self.queue.push_back(to);
        }
    }
}

/// For an analysis whose blocks hand over all they send at once; `Worklist` lets one send values while it goes through
/// a block. Works on the blocks of a graph until nothing changes: `run` goes over all of them in order again and again.
pub struct Sweep {
    pub blocks: usize,
    /// How often at most; for `follow`, the blocks to work on.
    pub rounds: usize,
}

impl Sweep {
    /// What is known at the start of each block that can run. `after` gives the blocks that can run after one, with
    /// what is known there, and `join` what holds on both of two ways to a block.
    pub fn run<S: Clone + PartialEq>(
        &self,
        start: S,
        after: impl Fn(usize, &S) -> Vec<(usize, S)>,
        join: impl Fn(&S, &S) -> S,
    ) -> Vec<Option<S>> {
        let mut known = vec![None; self.blocks];
        known[0] = Some(start);
        for _ in 0..self.rounds {
            let mut has_changed = false;
            for block in 0..self.blocks {
                let next = known[block].as_ref().map_or_default(|before| after(block, before));
                has_changed |= next.into_iter().fold(false, |has_changed, (to, value)| {
                    merge_into(&mut known[to], value, &join) || has_changed
                });
            }
            if !has_changed {
                break;
            }
        }
        known
    }

    /// As `run`, but goes on from the blocks that changed, the last one first. Nothing when the rounds are not enough.
    pub fn follow<S: Clone + PartialEq>(
        &self,
        start: S,
        mut after: impl FnMut(usize, S) -> Vec<(usize, S)>,
        join: impl Fn(&S, &S) -> S,
    ) -> Option<Vec<Option<S>>> {
        let mut known = vec![None; self.blocks];
        known[0] = Some(start);
        let mut open = vec![0];
        for _ in 0..self.rounds {
            let Some(block) = open.pop() else {
                return Some(known);
            };
            let next = known[block].clone().map_or_default(|before| after(block, before));
            for (to, value) in next {
                open.extend(merge_into(&mut known[to], value, &join).then_some(to));
            }
        }
        open.is_empty().then_some(known)
    }
}

/// Joins a value to what is known, and says whether that changed it.
fn merge_into<S: PartialEq>(known: &mut Option<S>, value: S, join: impl Fn(&S, &S) -> S) -> bool {
    let merged = match known {
        Some(old) => join(old, &value),
        None => value,
    };
    let has_changed = known.as_ref() != Some(&merged);
    *known = Some(merged);
    has_changed
}
