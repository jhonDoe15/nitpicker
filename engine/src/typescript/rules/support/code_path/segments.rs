//! `code-path-segment.js` and `fork-context.js` of ESLint 10.9.1: the segments of a code path and the fork contexts
//! that hold the parallel heads of a path while a statement or an expression forks it.
use super::links::{Link, standing, unlink};
use std::collections::HashSet;

pub type SegmentId = u32;
pub type ForkId = u32;

#[derive(Default)]
pub struct Segment {
    /// `prevSegments`: the reachable segments before this one, as ESLint keeps them, loops added once found.
    pub prev: Vec<SegmentId>,
    pub all_prev: Vec<SegmentId>,
    pub next: Vec<SegmentId>,
    pub all_next: Vec<SegmentId>,
    pub reachable: bool,
    pub looped_prev: Vec<SegmentId>,
    used: bool,
    /// Every link `prev` and `next` ever held, in order, with when it was added and removed on the graph's clock.
    prev_log: Vec<Link>,
    next_log: Vec<Link>,
}

struct Fork {
    upper: Option<ForkId>,
    count: usize,
    list: Vec<Vec<SegmentId>>,
}

#[derive(Clone, Copy)]
enum Made {
    Next,
    Unreachable,
    Disconnected,
}

/// The segments and fork contexts of every code path of a file.
#[derive(Default)]
pub struct Graph {
    segments: Vec<Segment>,
    forks: Vec<Fork>,
    clock: u32,
}

/// `removeFromArray`: `splice(indexOf(value), 1)`, which takes the last element when the value is missing.
fn remove(list: &mut Vec<SegmentId>, value: SegmentId) {
    match list.iter().position(|held| *held == value) {
        Some(at) => {
            list.remove(at);
        }
        None => {
            list.pop();
        }
    }
}

impl Graph {
    pub fn segment(&self, id: SegmentId) -> &Segment {
        &self.segments[id as usize]
    }

    /// The graph's clock: it ticks at every segment made and every link added.
    pub fn now(&self) -> u32 {
        self.clock
    }

    /// `prevSegments` as they stood at `at` on the clock.
    pub fn prev_at(&self, id: SegmentId, at: u32) -> Vec<SegmentId> {
        standing(&self.segment(id).prev_log, at)
    }

    /// `nextSegments` as they stood at `at` on the clock.
    pub fn next_at(&self, id: SegmentId, at: u32) -> Vec<SegmentId> {
        standing(&self.segment(id).next_log, at)
    }

    fn reachable(&self, id: SegmentId) -> bool {
        self.segments[id as usize].reachable
    }

    fn create(&mut self, all_prev: Vec<SegmentId>, reachable: bool) -> SegmentId {
        let prev: Vec<SegmentId> = all_prev
            .iter()
            .copied()
            .filter(|segment| self.reachable(*segment))
            .collect();
        self.clock += 1;
        let prev_log = prev.iter().map(|segment| Link::at(*segment, self.clock)).collect();
        self.segments.push(Segment {
            prev,
            all_prev,
            reachable,
            prev_log,
            ..Segment::default()
        });
        (self.segments.len() - 1) as SegmentId
    }

    pub fn new_root(&mut self) -> SegmentId {
        self.create(Vec::new(), true)
    }

    pub fn new_next(&mut self, all_prev: &[SegmentId]) -> SegmentId {
        let reachable = all_prev.iter().any(|segment| self.reachable(*segment));
        let flat = self.flatten(all_prev);
        self.create(flat, reachable)
    }

    fn new_unreachable(&mut self, all_prev: &[SegmentId]) -> SegmentId {
        let flat = self.flatten(all_prev);
        let segment = self.create(flat, false);
        self.mark_used(segment);
        segment
    }

    fn new_disconnected(&mut self, all_prev: &[SegmentId]) -> SegmentId {
        let reachable = all_prev.iter().any(|segment| self.reachable(*segment));
        self.create(Vec::new(), reachable)
    }

    /// `markUsed`: a segment the analysis entered links itself into the segments before it.
    pub fn mark_used(&mut self, id: SegmentId) {
        let segment = &mut self.segments[id as usize];
        if segment.used {
            return;
        }
        segment.used = true;
        let (reachable, all_prev) = (segment.reachable, segment.all_prev.clone());
        self.clock += 1;
        let clock = self.clock;
        for prev in all_prev {
            let prev = &mut self.segments[prev as usize];
            prev.all_next.push(id);
            if reachable {
                prev.next.push(id);
                prev.next_log.push(Link::at(id, clock));
            }
        }
    }

    /// `flattenUnusedSegments`: each segment never entered stands for the segments before it.
    fn flatten(&self, segments: &[SegmentId]) -> Vec<SegmentId> {
        let mut done: Vec<SegmentId> = Vec::new();
        let mut seen: HashSet<SegmentId> = HashSet::new();
        for segment in segments {
            if seen.contains(segment) {
                continue;
            }
            let held = &self.segments[*segment as usize];
            if held.used {
                if seen.insert(*segment) {
                    done.push(*segment);
                }
            } else {
                for prev in &held.all_prev {
                    if seen.insert(*prev) {
                        done.push(*prev);
                    }
                }
            }
        }
        done
    }

    /// `makeLooped`: links each segment of `from` back to the segment of `to` at the same place, and gives back the
    /// pairs linked.
    pub fn make_looped(&mut self, from: &[SegmentId], to: &[SegmentId]) -> Vec<(SegmentId, SegmentId)> {
        let (from, to) = (self.flatten(from), self.flatten(to));
        let mut linked = Vec::new();
        self.clock += 1;
        let clock = self.clock;
        for (from, to) in from.into_iter().zip(to) {
            let (from_reachable, to_reachable) = (self.reachable(from), self.reachable(to));
            let source = &mut self.segments[from as usize];
            if to_reachable {
                source.next.push(to);
                source.next_log.push(Link::at(to, clock));
            }
            source.all_next.push(to);
            let target = &mut self.segments[to as usize];
            if from_reachable {
                target.prev.push(from);
                target.prev_log.push(Link::at(from, clock));
            }
            target.all_prev.push(from);
            if target.all_prev.len() >= 2 {
                target.looped_prev.push(from);
            }
            linked.push((from, to));
        }
        linked
    }

    /// `disconnectSegments`: unlinks each segment of `prev` from the segment of `next` at the same place.
    pub fn disconnect(&mut self, prev: &[SegmentId], next: &[SegmentId]) {
        self.clock += 1;
        let clock = self.clock;
        for (before, after) in prev.iter().zip(next) {
            let source = &mut self.segments[*before as usize];
            unlink(&mut source.next, &mut source.next_log, *after, clock);
            remove(&mut source.all_next, *after);
            let target = &mut self.segments[*after as usize];
            unlink(&mut target.prev, &mut target.prev_log, *before, clock);
            remove(&mut target.all_prev, *before);
        }
    }

    pub fn new_root_fork(&mut self) -> ForkId {
        let root = self.new_root();
        self.forks.push(Fork {
            upper: None,
            count: 1,
            list: vec![vec![root]],
        });
        (self.forks.len() - 1) as ForkId
    }

    /// `ForkContext.newEmpty`: a fork under `parent`, of twice its width when it forks the leaving path.
    pub fn new_fork(&mut self, parent: ForkId, fork_leaving: bool) -> ForkId {
        let count = self.forks[parent as usize].count * if fork_leaving { 2 } else { 1 };
        self.forks.push(Fork {
            upper: Some(parent),
            count,
            list: Vec::new(),
        });
        (self.forks.len() - 1) as ForkId
    }

    pub fn upper(&self, fork: ForkId) -> Option<ForkId> {
        self.forks[fork as usize].upper
    }

    pub fn count(&self, fork: ForkId) -> usize {
        self.forks[fork as usize].count
    }

    pub fn head(&self, fork: ForkId) -> Vec<SegmentId> {
        self.forks[fork as usize].list.last().cloned().unwrap_or_default()
    }

    pub fn is_empty(&self, fork: ForkId) -> bool {
        self.forks[fork as usize].list.is_empty()
    }

    pub fn list(&self, fork: ForkId) -> &[Vec<SegmentId>] {
        &self.forks[fork as usize].list
    }

    pub fn is_reachable(&self, fork: ForkId) -> bool {
        self.head(fork).iter().any(|segment| self.reachable(*segment))
    }

    fn make(&mut self, fork: ForkId, (begin, end): (isize, isize), made: Made) -> Vec<SegmentId> {
        let length = self.forks[fork as usize].list.len() as isize;
        let begin = if begin >= 0 { begin } else { length + begin };
        let end = if end >= 0 { end } else { length + end };
        let count = self.forks[fork as usize].count;
        (0..count)
            .map(|place| {
                let list = &self.forks[fork as usize].list;
                let all_prev: Vec<SegmentId> = (begin.max(0)..=end)
                    .filter_map(|at| list.get(at as usize).and_then(|heads| heads.get(place)).copied())
                    .collect();
                match made {
                    Made::Next => self.new_next(&all_prev),
                    Made::Unreachable => self.new_unreachable(&all_prev),
                    Made::Disconnected => self.new_disconnected(&all_prev),
                }
            })
            .collect()
    }

    pub fn make_next(&mut self, fork: ForkId, range: (isize, isize)) -> Vec<SegmentId> {
        self.make(fork, range, Made::Next)
    }

    pub fn make_unreachable(&mut self, fork: ForkId, range: (isize, isize)) -> Vec<SegmentId> {
        self.make(fork, range, Made::Unreachable)
    }

    pub fn make_disconnected(&mut self, fork: ForkId, range: (isize, isize)) -> Vec<SegmentId> {
        self.make(fork, range, Made::Disconnected)
    }

    /// `mergeExtraSegments`: halves a list wider than the fork by joining its two halves pairwise.
    fn merged(&mut self, fork: ForkId, segments: Vec<SegmentId>) -> Vec<SegmentId> {
        let count = self.forks[fork as usize].count;
        let mut current = segments;
        while current.len() > count {
            let half = current.len() / 2;
            current = (0..half)
                .map(|at| self.new_next(&[current[at], current[at + half]]))
                .collect();
        }
        current
    }

    pub fn add(&mut self, fork: ForkId, segments: Vec<SegmentId>) {
        let merged = self.merged(fork, segments);
        self.forks[fork as usize].list.push(merged);
    }

    pub fn replace_head(&mut self, fork: ForkId, segments: Vec<SegmentId>) {
        let merged = self.merged(fork, segments);
        let list = &mut self.forks[fork as usize].list;
        list.pop();
        list.push(merged);
    }

    pub fn add_all(&mut self, fork: ForkId, other: ForkId) {
        let copied = self.forks[other as usize].list.clone();
        self.forks[fork as usize].list.extend(copied);
    }

    /// `addAll` from a fork context nothing reads again: its lists move instead of being copied. A chain of `&&` or
    /// `||` hands each operand's lists up to the enclosing operator, so copying them would cost the square of the
    /// chain's length; moving into the still empty lists of the enclosing operator costs nothing.
    pub fn move_all(&mut self, fork: ForkId, other: ForkId) {
        let moved = std::mem::take(&mut self.forks[other as usize].list);
        let list = &mut self.forks[fork as usize].list;
        if list.is_empty() {
            *list = moved;
        } else {
            list.extend(moved);
        }
    }

    pub fn clear(&mut self, fork: ForkId) {
        self.forks[fork as usize].list.clear();
    }
}
