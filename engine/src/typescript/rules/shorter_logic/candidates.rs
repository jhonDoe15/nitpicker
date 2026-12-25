//! `shared/logic/shorter/candidates.mts`: every skeleton one step shorter, by dropping an operand of a chain or by
//! merging two operands of a chain into one, smallest first.
use super::skeleton::{Op, Skeleton, chain, leaves_of, skeleton_key};
use std::collections::HashSet;

const MAX_POOL: usize = 6;

/// The leaves a candidate must keep (`pinned`) and those whose operands may throw (`throwers`), by leaf id.
pub struct Guard {
    pub pinned: HashSet<usize>,
    pub throwers: HashSet<usize>,
}

#[derive(Clone)]
pub enum Step {
    Delete { index: usize },
    Merge { first: usize, second: usize },
}

#[derive(Clone)]
pub struct Candidate {
    pub step: Step,
    pub site: Skeleton,
    pub result: Skeleton,
    pub size: usize,
}

fn replace_child(node: &Skeleton, index: usize, child: Skeleton) -> Skeleton {
    match node {
        Skeleton::Not(_) => Skeleton::Not(Box::new(child)),
        Skeleton::Chain(op, kids) => {
            let kids = kids
                .iter()
                .enumerate()
                .map(|(at, kid)| if at == index { child.clone() } else { kid.clone() })
                .collect();
            chain(*op, kids)
        }
        Skeleton::Leaf(_) => panic!("A path through a skeleton must pass through operators"),
    }
}

fn with_replaced(root: &Skeleton, path: &[usize], replacement: Skeleton) -> Skeleton {
    let Some((first, rest)) = path.split_first() else {
        return replacement;
    };
    let kid = &root.kids()[*first];
    replace_child(root, *first, with_replaced(kid, rest, replacement))
}

fn chain_sites(root: &Skeleton) -> Vec<(Skeleton, Vec<usize>)> {
    let mut sites = Vec::new();
    let mut pending = vec![(root.clone(), Vec::new())];
    let mut at = 0;
    while at < pending.len() {
        let (node, path) = pending[at].clone();
        at += 1;
        if matches!(node, Skeleton::Chain(..)) {
            sites.push((node.clone(), path.clone()));
        }
        for (index, kid) in node.kids().iter().enumerate() {
            let mut deeper = path.clone();
            deeper.push(index);
            pending.push((kid.clone(), deeper));
        }
    }
    sites
}

fn holds_any(node: &Skeleton, set: &HashSet<usize>) -> bool {
    leaves_of(node).iter().any(|leaf| set.contains(&leaf.id))
}

fn chain_parts(node: &Skeleton) -> (Op, &[Skeleton]) {
    match node {
        Skeleton::Chain(op, kids) => (*op, kids),
        _ => panic!("a chain site"),
    }
}

fn deletions(site: &Skeleton, path: &[usize], root: &Skeleton, guard: &Guard) -> Vec<Candidate> {
    let (op, kids) = chain_parts(site);
    let keys: Vec<String> = kids.iter().map(skeleton_key).collect();
    let mut found = Vec::new();
    for (index, kid) in kids.iter().enumerate() {
        let twins = keys.iter().filter(|other| **other == keys[index]).count();
        if holds_any(kid, &guard.pinned) || twins > 1 {
            continue;
        }
        let rest = kids
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != index)
            .map(|(_, kid)| kid.clone())
            .collect();
        let result = with_replaced(root, path, chain(op, rest));
        found.push(Candidate {
            step: Step::Delete { index },
            site: site.clone(),
            result,
            size: 0,
        });
    }
    found
}

fn atoms_of(kid: &Skeleton, op: Op) -> Vec<Skeleton> {
    match kid {
        Skeleton::Chain(inner, kids) if *inner == op.dual() => kids.clone(),
        other => vec![other.clone()],
    }
}

fn subsets(pool: &[Skeleton]) -> Vec<Vec<Skeleton>> {
    let full = (1usize << pool.len()) - 1;
    (1..full)
        .map(|mask| {
            pool.iter()
                .enumerate()
                .filter(|(at, _)| (mask >> at) & 1 == 1)
                .map(|(_, atom)| atom.clone())
                .collect()
        })
        .collect()
}

fn is_same(left: &[Skeleton], right: &[Skeleton]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(atom, other)| skeleton_key(atom) == skeleton_key(other))
}

fn merges_of_pair(
    site: &Skeleton,
    path: &[usize],
    (root, guard): (&Skeleton, &Guard),
    (first, second): (usize, usize),
) -> Vec<Candidate> {
    let (op, kids) = chain_parts(site);
    let sides = [atoms_of(&kids[first], op), atoms_of(&kids[second], op)];
    let pool: Vec<Skeleton> = sides.iter().flatten().cloned().collect();
    let is_free = pool
        .iter()
        .all(|atom| !(holds_any(atom, &guard.pinned) || holds_any(atom, &guard.throwers)));
    if !is_free || pool.len() > MAX_POOL {
        return Vec::new();
    }
    let mut found = Vec::new();
    for kept in subsets(&pool) {
        if sides.iter().any(|side| is_same(side, &kept)) {
            continue;
        }
        let merged = chain(op.dual(), kept);
        let kept_kids = kids
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != second)
            .map(|(at, kid)| if at == first { merged.clone() } else { kid.clone() })
            .collect();
        let result = with_replaced(root, path, chain(op, kept_kids));
        found.push(Candidate {
            step: Step::Merge { first, second },
            site: site.clone(),
            result,
            size: 0,
        });
    }
    found
}

fn pair_merges(site: &Skeleton, path: &[usize], root: &Skeleton, guard: &Guard) -> Vec<Candidate> {
    let count = site.kids().len();
    let mut found = Vec::new();
    for first in 0..count {
        for second in first + 1..count {
            found.extend(merges_of_pair(site, path, (root, guard), (first, second)));
        }
    }
    found
}

fn has_twins(root: &Skeleton) -> bool {
    if let Skeleton::Chain(_, kids) = root {
        let keys: HashSet<String> = kids.iter().map(skeleton_key).collect();
        if keys.len() < kids.len() {
            return true;
        }
    }
    root.kids().iter().any(has_twins)
}

/// `candidatesOf`: in site order (breadth first), deletions before merges, then stably by size.
pub fn candidates_of(root: &Skeleton, guard: &Guard) -> Vec<Candidate> {
    let mut all = Vec::new();
    for (site, path) in chain_sites(root) {
        all.extend(deletions(&site, &path, root, guard));
        all.extend(pair_merges(&site, &path, root, guard));
    }
    let mut kept: Vec<Candidate> = all
        .into_iter()
        .filter(|candidate| !has_twins(&candidate.result))
        .collect();
    for candidate in &mut kept {
        candidate.size = leaves_of(&candidate.result).len();
    }
    kept.sort_by_key(|candidate| candidate.size);
    kept
}
