//! refa's `DFA.fromFA` (the subset construction, one DFA node per reachable set of NFA nodes, refused past the
//! factory's limit) and the comparison of `minimize` + `structurallyEqual`, which for minimal DFAs is the comparison
//! of their languages.
use super::Fail;
use super::nfa::{Graph, Nfa, State};
use std::collections::{HashMap, VecDeque};

mod valmari;

pub struct Dfa {
    pub finals: Vec<bool>,
    /// The transitions of each node as disjoint, sorted ranges with their target.
    pub out: Vec<Vec<((u32, u32), usize)>>,
}

/// The ranges of the given transitions cut where any of them starts or ends, each with the targets it reaches.
fn split<T: Copy + Eq + std::hash::Hash>(edges: &[(&[(u32, u32)], T)]) -> Vec<((u32, u32), Vec<T>)> {
    let mut cuts: Vec<u64> = Vec::new();
    for (ranges, _) in edges {
        for (low, high) in *ranges {
            cuts.push(u64::from(*low));
            cuts.push(u64::from(*high) + 1);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<((u32, u32), Vec<T>)> = Vec::new();
    for pair in cuts.windows(2) {
        let (low, high) = (pair[0] as u32, (pair[1] - 1) as u32);
        let mut targets: Vec<T> = Vec::new();
        for (ranges, target) in edges {
            let inside = ranges
                .binary_search_by(|(from, to)| {
                    if *to < low {
                        std::cmp::Ordering::Less
                    } else if *from > low {
                        std::cmp::Ordering::Greater
                    } else {
                        std::cmp::Ordering::Equal
                    }
                })
                .is_ok();
            if inside && !targets.contains(target) {
                targets.push(*target);
            }
        }
        if !targets.is_empty() {
            out.push(((low, high), targets));
        }
    }
    out
}

/// `DFA.fromFA(nfa, new DFA.LimitedNodeFactory(limit))`.
pub fn from_nfa(graph: &Graph, nfa: &Nfa, limit: usize) -> Result<Dfa, Fail> {
    let mut ids: HashMap<Vec<State>, usize> = HashMap::new();
    let mut subsets: Vec<Vec<State>> = vec![vec![nfa.initial]];
    ids.insert(vec![nfa.initial], 0);
    let mut dfa = Dfa {
        finals: vec![nfa.is_final(nfa.initial)],
        out: vec![Vec::new()],
    };
    let mut queue = VecDeque::from([0usize]);
    while let Some(state) = queue.pop_front() {
        let edges: Vec<(&[(u32, u32)], State)> = subsets[state]
            .iter()
            .flat_map(|node| graph.out(*node).0.iter().map(|(to, set)| (set.ranges.as_slice(), *to)))
            .collect();
        let mut transitions = Vec::new();
        for (range, mut targets) in split(&edges) {
            targets.sort_unstable();
            let target = match ids.get(&targets) {
                Some(known) => *known,
                None => {
                    if subsets.len() >= limit {
                        return Err(Fail::Thrown);
                    }
                    let id = subsets.len();
                    dfa.finals.push(targets.iter().any(|node| nfa.is_final(*node)));
                    dfa.out.push(Vec::new());
                    ids.insert(targets.clone(), id);
                    subsets.push(targets);
                    queue.push_back(id);
                    id
                }
            };
            match transitions.last_mut() {
                Some(((_, high), last)) if *last == target && *high + 1 == range.0 => *high = range.1,
                _ => transitions.push((range, target)),
            }
        }
        dfa.out[state] = transitions;
    }
    Ok(dfa)
}

/// `minimize()`: the DFA cut to the nodes that reach a final node, then with equivalent nodes merged. The minimal
/// DFA is unique, so its shape does not depend on how refa numbers nodes.
pub fn minimize(dfa: &Dfa) -> Dfa {
    let count = dfa.finals.len();
    let mut alive: Vec<bool> = dfa.finals.clone();
    let mut changed = true;
    while changed {
        changed = false;
        for state in 0..count {
            if !alive[state] && dfa.out[state].iter().any(|(_, to)| alive[*to]) {
                alive[state] = true;
                changed = true;
            }
        }
    }
    if !alive[0] {
        return Dfa {
            finals: vec![false],
            out: vec![Vec::new()],
        };
    }
    let live = |out: &Vec<((u32, u32), usize)>| -> Vec<((u32, u32), usize)> {
        out.iter().copied().filter(|(_, to)| alive[*to]).collect()
    };
    let class = classes(dfa, &alive);
    let mut number: HashMap<usize, usize> = HashMap::new();
    let mut order = vec![0usize];
    number.insert(class[0], 0);
    let mut at = 0;
    let mut minimal = Dfa {
        finals: Vec::new(),
        out: Vec::new(),
    };
    while at < order.len() {
        let state = order[at];
        at += 1;
        let mut out = Vec::new();
        for (range, to) in live(&dfa.out[state]) {
            let fresh = number.len();
            let target = *number.entry(class[to]).or_insert_with(|| {
                order.push(to);
                fresh
            });
            out.push((range, target));
        }
        minimal.finals.push(dfa.finals[state]);
        minimal.out.push(merged(out.into_iter()));
    }
    minimal
}

/// The equivalence class of each live node: the block partition of Valmari's "Fast brief practical DFA
/// minimization", as refa computes it, over the live nodes and the characters cut into disjoint ranges.
fn classes(dfa: &Dfa, alive: &[bool]) -> Vec<usize> {
    let states: Vec<usize> = (0..alive.len()).filter(|state| alive[*state]).collect();
    let index: HashMap<usize, usize> = states.iter().enumerate().map(|(at, state)| (*state, at)).collect();
    let mut cuts: Vec<u64> = Vec::new();
    for state in &states {
        for ((low, high), _) in &dfa.out[*state] {
            cuts.push(u64::from(*low));
            cuts.push(u64::from(*high) + 1);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    let (mut tails, mut labels, mut heads) = (Vec::new(), Vec::new(), Vec::new());
    for (from, state) in states.iter().enumerate() {
        for ((low, high), to) in &dfa.out[*state] {
            let Some(head) = index.get(to) else { continue };
            let first = cuts.partition_point(|cut| *cut < u64::from(*low));
            let last = cuts.partition_point(|cut| *cut <= u64::from(*high));
            for label in first..last {
                tails.push(from);
                labels.push(label);
                heads.push(*head);
            }
        }
    }
    let finals: Vec<usize> = states
        .iter()
        .enumerate()
        .filter(|(_, state)| dfa.finals[**state])
        .map(|(at, _)| at)
        .collect();
    let blocks = valmari::blocks(states.len(), &finals, &tails, &labels, &heads);
    let mut class = vec![usize::MAX; alive.len()];
    for (at, state) in states.iter().enumerate() {
        class[*state] = blocks[at];
    }
    class
}

fn merged(out: impl Iterator<Item = ((u32, u32), usize)>) -> Vec<((u32, u32), usize)> {
    let mut list: Vec<((u32, u32), usize)> = Vec::new();
    for (range, to) in out {
        match list.last_mut() {
            Some(((_, high), last)) if *last == to && *high + 1 == range.0 => *high = range.1,
            _ => list.push((range, to)),
        }
    }
    list
}

/// `structurallyEqual` of two minimized DFAs, with refa's walk: transitions compared in order, and a node of the first
/// DFA met again counts as equal whatever node of the other it meets.
pub fn structurally_equal(one: &Dfa, other: &Dfa) -> bool {
    structurally_equal_within(one, other, usize::MAX).unwrap_or(false)
}

/// `structurallyEqual`, `None` where its walk goes deeper than `depth`: refa recurses, and deep enough JavaScript
/// runs out of stack, which the plugin catches as an unknown answer at a depth the engine cannot know.
pub fn structurally_equal_within(one: &Dfa, other: &Dfa, depth: usize) -> Option<bool> {
    let count = |dfa: &Dfa| dfa.finals.iter().filter(|last| **last).count();
    if count(one) != count(other) {
        return Some(false);
    }
    let mut visited = vec![false; one.finals.len()];
    equal_from(one, other, (0, 0), &mut visited, depth)
}

fn equal_from(one: &Dfa, other: &Dfa, pair: (usize, usize), visited: &mut Vec<bool>, depth: usize) -> Option<bool> {
    let (left, right) = pair;
    if visited[left] {
        return Some(true);
    }
    if depth == 0 {
        return None;
    }
    visited[left] = true;
    if one.finals[left] != other.finals[right] || one.out[left].len() != other.out[right].len() {
        return Some(false);
    }
    for ((range, to), (other_range, other_to)) in one.out[left].iter().zip(&other.out[right]) {
        if range != other_range || !equal_from(one, other, (*to, *other_to), visited, depth - 1)? {
            return Some(false);
        }
    }
    Some(true)
}
