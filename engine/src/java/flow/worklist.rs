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
