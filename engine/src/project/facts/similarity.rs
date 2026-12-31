//! How much of two token lists is the same, from the fewest tokens to remove and add between them (Myers' edit
//! distance). The work for a pair and for a run is capped: a pair past the cap counts as not alike.
#[cfg(test)]
mod tests;

use rustc_hash::FxHashMap;
use std::rc::Rc;

const MAX_COMPARED_TOKENS: usize = 20_000;
const PAIR_WORK_CAP: i64 = 4_000_000;
const ALWAYS_COMPARED_WORK: usize = 10_000;
const RUN_WORK_BUDGET: i64 = 60_000_000;
const GUARD_SLOTS: usize = 3;

struct Tokens {
    ids: Vec<u32>,
    counts: FxHashMap<u32, usize>,
}

pub struct Similarity<'t> {
    vocabulary: FxHashMap<&'t str, u32>,
    /// By where the list starts: every list outlives the comparison.
    known: FxHashMap<*const String, Rc<Tokens>>,
    remaining: i64,
}

struct Search<'s> {
    left: &'s [u32],
    right: &'s [u32],
    limit: usize,
    /// The place in `left` that a path on each diagonal has reached.
    furthest: Vec<i64>,
    work: i64,
}

fn same_start(left: &[u32], right: &[u32]) -> usize {
    left.iter().zip(right).take_while(|(left, right)| left == right).count()
}

fn same_end(left: &[u32], right: &[u32]) -> usize {
    let pairs = left.iter().rev().zip(right.iter().rev());
    pairs.take_while(|(left, right)| left == right).count()
}

impl Search<'_> {
    /// Takes the path on a diagonal one edit further, and says whether it reached both ends.
    fn extend(&mut self, edits: i64, diagonal: i64) -> bool {
        let slot = (self.limit as i64 + 1 + diagonal) as usize;
        let (before, after) = (self.furthest[slot - 1], self.furthest[slot + 1]);
        let is_down = diagonal == -edits || (diagonal != edits && before < after);
        let start = if is_down { after } else { before + 1 };
        let rest = |tokens: &'_ [u32], from: i64| usize::try_from(from).unwrap_or(usize::MAX).min(tokens.len());
        let same = same_start(
            &self.left[rest(self.left, start)..],
            &self.right[rest(self.right, start - diagonal)..],
        );
        let end = start + same as i64;
        self.work += 1 + same as i64;
        self.furthest[slot] = end;
        end >= self.left.len() as i64 && end - diagonal >= self.right.len() as i64
    }

    /// The edits between both lists, `None` past the limit or when it takes more than `cap` work.
    fn distance(&mut self, cap: i64) -> Option<usize> {
        for edits in 0..=self.limit {
            if self.work > cap {
                return None;
            }
            let edits_made = edits as i64;
            if (0..=edits_made).any(|step| self.extend(edits_made, 2 * step - edits_made)) {
                return Some(edits);
            }
        }
        None
    }
}

impl<'t> Similarity<'t> {
    pub fn new() -> Similarity<'t> {
        Similarity {
            vocabulary: FxHashMap::default(),
            known: FxHashMap::default(),
            remaining: RUN_WORK_BUDGET,
        }
    }

    fn read(&mut self, tokens: &'t [String]) -> Rc<Tokens> {
        if let Some(known) = self.known.get(&tokens.as_ptr()) {
            return known.clone();
        }
        let mut ids = Vec::with_capacity(tokens.len());
        let mut counts = FxHashMap::default();
        for token in tokens {
            let next = self.vocabulary.len() as u32;
            let id = *self.vocabulary.entry(token).or_insert(next);
            ids.push(id);
            *counts.entry(id).or_default() += 1;
        }
        let read = Rc::new(Tokens { ids, counts });
        self.known.insert(tokens.as_ptr(), read.clone());
        read
    }

    fn distance(&mut self, left: &[u32], right: &[u32], limit: usize) -> Option<usize> {
        let start = same_start(left, right);
        let (left, right) = (&left[start..], &right[start..]);
        let end = same_end(left, right);
        let (left, right) = (&left[..left.len() - end], &right[..right.len() - end]);
        let total = left.len() + right.len();
        if total > MAX_COMPARED_TOKENS {
            return None;
        }
        let limit = limit.min(total);
        let is_small = (limit + 1) * (limit + 1 + total) <= ALWAYS_COMPARED_WORK;
        let mut search = Search {
            left,
            right,
            limit,
            furthest: vec![0; 2 * limit + GUARD_SLOTS],
            work: 0,
        };
        let cap = if is_small {
            i64::MAX
        } else {
            PAIR_WORK_CAP.min(self.remaining)
        };
        let distance = search.distance(cap);
        self.remaining -= search.work;
        distance
    }

    /// The share of the tokens that both lists have in one order, 0 when it is below `minimum`.
    pub fn of(&mut self, left: &'t [String], right: &'t [String], minimum: f64) -> f64 {
        let total = left.len() + right.len();
        let share = |same: usize| (2 * same) as f64 / total as f64;
        if total == 0 || share(left.len().min(right.len())) < minimum {
            return 0.0;
        }
        let (left, right) = (self.read(left), self.read(right));
        let common = |id: &u32, count: &usize| right.counts.get(id).map_or(0, |other| *count.min(other));
        if share(left.counts.iter().map(|(id, count)| common(id, count)).sum()) < minimum {
            return 0.0;
        }
        let limit = ((1.0 - minimum) * total as f64).ceil() as usize;
        let similarity = self
            .distance(&left.ids, &right.ids, limit)
            .map_or(0.0, |distance| (total as f64 - distance as f64) / total as f64);
        if similarity >= minimum { similarity } else { 0.0 }
    }
}
