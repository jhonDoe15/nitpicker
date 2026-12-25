//! The path counts `RulesOfHooks.ts` works out when a code path ends: how many paths from the start reach a
//! segment, how many lead from it to an end, how short the way back to the start is, and which segments a cycle
//! passes through. The counts are exact, as the JavaScript `BigInt`s are.
use crate::typescript::rules::support::code_path::Ends;
use crate::typescript::rules::support::code_path::segments::{Graph, SegmentId};
use num_bigint::BigUint;
use std::collections::{HashMap, HashSet};

/// How deep a count may recurse before the file is left to ESLint, whose own stack runs out somewhere past it.
const DEPTH: usize = 4000;

pub struct Paths<'g> {
    graph: &'g Graph,
    thrown: HashSet<SegmentId>,
    at: u32,
    from_start: HashMap<SegmentId, BigUint>,
    to_end: HashMap<SegmentId, BigUint>,
    shortest: HashMap<SegmentId, Option<u64>>,
    pub cyclic: HashSet<SegmentId>,
    pub too_deep: bool,
}

pub const INFINITY: u64 = u64::MAX;

impl<'g> Paths<'g> {
    pub fn new(graph: &'g Graph, ends: &Ends) -> Paths<'g> {
        let thrown = ends.thrown.iter().copied().collect();
        Paths {
            graph,
            thrown,
            at: ends.at,
            from_start: HashMap::new(),
            to_end: HashMap::new(),
            shortest: HashMap::new(),
            cyclic: HashSet::new(),
            too_deep: false,
        }
    }

    fn mark_cycle(&mut self, history: &[SegmentId], segment: SegmentId) {
        let at = history
            .iter()
            .position(|seen| *seen == segment)
            .expect("segment in history");
        self.cyclic.extend(history[at + 1..].iter().copied());
    }

    /// `countPathsFromStart`.
    pub fn from_start(&mut self, segment: SegmentId, history: &mut Vec<SegmentId>) -> BigUint {
        if history.contains(&segment) {
            self.mark_cycle(history, segment);
            return BigUint::ZERO;
        }
        if let Some(paths) = self.from_start.get(&segment) {
            return paths.clone();
        }
        if history.len() > DEPTH {
            self.too_deep = true;
            return BigUint::ZERO;
        }
        let (found, prev) = (self.graph.segment(segment), self.graph.prev_at(segment, self.at));
        let paths = if self.thrown.contains(&segment) {
            BigUint::ZERO
        } else if prev.is_empty() {
            BigUint::from(1u8)
        } else {
            history.push(segment);
            let mut total = BigUint::ZERO;
            for prev in prev {
                total += self.from_start(prev, history);
            }
            history.pop();
            total
        };
        if found.reachable && paths == BigUint::ZERO {
            self.from_start.remove(&segment);
        } else {
            self.from_start.insert(segment, paths.clone());
        }
        paths
    }

    /// `countPathsToEnd`.
    pub fn to_end(&mut self, segment: SegmentId, history: &mut Vec<SegmentId>) -> BigUint {
        if history.contains(&segment) {
            self.mark_cycle(history, segment);
            return BigUint::ZERO;
        }
        if let Some(paths) = self.to_end.get(&segment) {
            return paths.clone();
        }
        if history.len() > DEPTH {
            self.too_deep = true;
            return BigUint::ZERO;
        }
        let next = self.graph.next_at(segment, self.at);
        let paths = if self.thrown.contains(&segment) {
            BigUint::ZERO
        } else if next.is_empty() {
            BigUint::from(1u8)
        } else {
            history.push(segment);
            let mut total = BigUint::ZERO;
            for next in next {
                total += self.to_end(next, history);
            }
            history.pop();
            total
        };
        self.to_end.insert(segment, paths.clone());
        paths
    }

    /// `shortestPathLengthToStart`, with `INFINITY` for `Infinity`.
    pub fn shortest_to_start(&mut self, segment: SegmentId, depth: usize) -> u64 {
        match self.shortest.get(&segment) {
            Some(None) => return INFINITY,
            Some(Some(length)) => return *length,
            None => {}
        }
        if depth > DEPTH {
            self.too_deep = true;
            return INFINITY;
        }
        self.shortest.insert(segment, None);
        let prev = self.graph.prev_at(segment, self.at);
        let length = if prev.is_empty() {
            1
        } else {
            let mut length = INFINITY;
            for prev in prev {
                length = length.min(self.shortest_to_start(prev, depth + 1));
            }
            length.saturating_add(1)
        };
        self.shortest.insert(segment, Some(length));
        length
    }
}
