//! refa's intersection of two NFAs: `isDisjointWith`, which walks the product breadth-first as it makes it and gives
//! up past 10,000 made nodes, and the product that `DFA.fromIntersection` makes whole before it makes it
//! deterministic.
use super::{Graph, Nfa, State};
use crate::typescript::rules::regexp::automata::Fail;
use std::collections::HashMap;

const DISJOINT_NODES: usize = 10_000;

/// Beyond this many product nodes refa would still go on, slower than any lint run should take: the file goes back.
const PRODUCT_NODES: usize = 1_000_000;

struct Product<'g> {
    graph: &'g Graph,
    left: &'g Nfa,
    right: &'g Nfa,
    ids: HashMap<(State, State), usize>,
    pairs: Vec<(State, State)>,
}

impl Product<'_> {
    fn new<'g>(graph: &'g Graph, left: &'g Nfa, right: &'g Nfa) -> Product<'g> {
        let initial = (left.initial, right.initial);
        Product {
            graph,
            left,
            right,
            ids: HashMap::from([(initial, 0)]),
            pairs: vec![initial],
        }
    }

    fn is_final(&self, node: usize) -> bool {
        let (left, right) = self.pairs[node];
        self.left.is_final(left) && self.right.is_final(right)
    }

    /// `addOutgoing`: the targets of a product node with their characters, in the order refa links them; `limit`
    /// counts the made nodes, the initial one not among them.
    fn out(&mut self, node: usize, limit: usize, fail: Fail) -> Result<Vec<(usize, Vec<(u32, u32)>)>, Fail> {
        let (left, right) = self.pairs[node];
        let mut out: Vec<(usize, Vec<(u32, u32)>)> = Vec::new();
        for (left_to, left_set) in &self.graph.out(left).0 {
            for (right_to, right_set) in &self.graph.out(right).0 {
                let shared = left_set.intersect(right_set);
                if shared.is_empty() {
                    continue;
                }
                let key = (*left_to, *right_to);
                let target = match self.ids.get(&key) {
                    Some(known) => *known,
                    None => {
                        if self.pairs.len() > limit {
                            return Err(fail);
                        }
                        self.ids.insert(key, self.pairs.len());
                        self.pairs.push(key);
                        self.pairs.len() - 1
                    }
                };
                match out.iter_mut().find(|(at, _)| *at == target) {
                    Some((_, ranges)) => *ranges = merge(ranges, &shared.ranges),
                    None => out.push((target, shared.ranges.clone())),
                }
            }
        }
        Ok(out)
    }
}

fn merge(one: &[(u32, u32)], other: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut all: Vec<(u32, u32)> = one.iter().chain(other).copied().collect();
    all.sort_unstable();
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (low, high) in all {
        match out.last_mut() {
            Some((_, last)) if u64::from(low) <= u64::from(*last) + 1 => *last = (*last).max(high),
            _ => out.push((low, high)),
        }
    }
    out
}

/// `isDisjointWith(left, right)`: `Thrown` past 10,000 made product nodes.
pub fn is_disjoint(graph: &Graph, left: &Nfa, right: &Nfa) -> Result<bool, Fail> {
    let mut product = Product::new(graph, left, right);
    let mut visited = vec![false];
    let mut now = vec![0usize];
    while !now.is_empty() {
        let mut next = Vec::new();
        for node in now {
            if visited[node] {
                continue;
            }
            visited[node] = true;
            if product.is_final(node) {
                return Ok(false);
            }
            let out = product.out(node, DISJOINT_NODES, Fail::Thrown)?;
            visited.resize(product.pairs.len(), false);
            next.extend(out.into_iter().map(|(to, _)| to));
        }
        now = next;
    }
    Ok(true)
}

/// The whole product of two NFAs as an NFA of its own graph, for the subset construction.
pub fn product(graph: &Graph, left: &Nfa, right: &Nfa) -> Result<(Graph, Nfa), Fail> {
    let mut product = Product::new(graph, left, right);
    let mut edges: Vec<Vec<(usize, Vec<(u32, u32)>)>> = Vec::new();
    let mut at = 0;
    while at < product.pairs.len() {
        edges.push(product.out(at, PRODUCT_NODES, Fail::Refused)?);
        at += 1;
    }
    let max = left.max;
    let mut made = Graph::default();
    made.nodes.resize_with(product.pairs.len(), Default::default);
    for (from, out) in edges.into_iter().enumerate() {
        for (to, ranges) in out {
            made.link(
                from,
                to,
                &crate::typescript::rules::regexp::analysis::chars::CharSet::of(max, ranges),
            );
        }
    }
    let finals = (0..product.pairs.len())
        .filter(|node| product.is_final(*node))
        .collect();
    Ok((
        made,
        Nfa {
            initial: 0,
            finals,
            max,
        },
    ))
}
