//! The graph operations of refa's NFA (`baseAppend`, `baseUnion` and its node-saving merges, `baseQuantify`, ...),
//! in refa's order of nodes and transitions.
use super::{Factory, Graph, Nfa, State};
use crate::typescript::rules::regexp::automata::Fail;
use std::collections::{HashMap, HashSet};

/// `baseMakeEmpty`.
pub fn make_empty(graph: &mut Graph, base: &mut Nfa) {
    graph.unlink_all_in(base.initial);
    graph.unlink_all_out(base.initial);
    base.finals.clear();
}

/// `baseNormalize`: a fresh initial node when the initial node has incoming transitions.
pub fn normalize(graph: &mut Graph, factory: &mut Factory, base: &mut Nfa) -> Result<(), Fail> {
    let old = base.initial;
    if graph.nodes[old].inc.is_empty() {
        return Ok(());
    }
    let initial = factory.create(graph)?;
    for (to, via) in graph.nodes[old].out.0.clone() {
        graph.link(initial, if to == old { initial } else { to }, &via);
    }
    for (from, via) in graph.nodes[old].inc.0.clone() {
        graph.link(from, initial, &via);
    }
    graph.unlink_all_in(old);
    if base.is_final(old) {
        base.add_final(initial);
    }
    Ok(())
}

/// `factoryCopy` of a sub graph: the nodes reachable from its initial node, made anew in depth-first order.
pub fn copy(graph: &mut Graph, factory: &mut Factory, source: &Nfa) -> Result<Nfa, Fail> {
    let initial = factory.create(graph)?;
    let mut made: HashMap<State, State> = HashMap::from([(source.initial, initial)]);
    let mut finals = Vec::new();
    let mut visited: HashSet<State> = HashSet::new();
    let mut stack = vec![source.initial];
    while let Some(node) = stack.pop() {
        if !visited.insert(node) {
            continue;
        }
        let translated = translate(graph, factory, &mut made, node)?;
        if source.is_final(node) && !finals.contains(&translated) {
            finals.push(translated);
        }
        for (to, via) in graph.nodes[node].out.0.clone() {
            stack.push(to);
            let target = translate(graph, factory, &mut made, to)?;
            graph.link(translated, target, &via);
        }
    }
    let mut result = Nfa {
        initial,
        finals,
        max: source.max,
    };
    normalize(graph, factory, &mut result)?;
    Ok(result)
}

fn translate(
    graph: &mut Graph,
    factory: &mut Factory,
    made: &mut HashMap<State, State>,
    node: State,
) -> Result<State, Fail> {
    if let Some(known) = made.get(&node) {
        return Ok(*known);
    }
    let fresh = factory.create(graph)?;
    made.insert(node, fresh);
    Ok(fresh)
}

/// `baseAppend`: `after`'s nodes become part of `base`.
pub fn append_graph(graph: &mut Graph, base: &mut Nfa, after: &Nfa) {
    if base.finals.is_empty() {
        return;
    }
    if after.finals.is_empty() {
        make_empty(graph, base);
        return;
    }
    let edges = graph.nodes[after.initial].out.0.clone();
    for last in base.finals.clone() {
        for (to, via) in &edges {
            graph.link(last, *to, via);
        }
    }
    for (to, _) in &edges {
        graph.unlink(after.initial, *to);
    }
    if !after.is_final(after.initial) {
        base.finals.clear();
    }
    for last in &after.finals {
        if *last != after.initial {
            base.add_final(*last);
        }
    }
}

/// `NFA#append` with the default factory: normalize, then append a copy of `other`.
pub fn append(graph: &mut Graph, base: &mut Nfa, other: &Nfa) -> Result<(), Fail> {
    let mut factory = Factory::new(10_000);
    normalize(graph, &mut factory, base)?;
    let copied = copy(graph, &mut factory, other)?;
    append_graph(graph, base, &copied);
    Ok(())
}

/// `NFA#union` with the default factory: normalize, then union a copy of `other`.
pub fn union_copy(graph: &mut Graph, base: &mut Nfa, other: &Nfa) -> Result<(), Fail> {
    let mut factory = Factory::new(10_000);
    normalize(graph, &mut factory, base)?;
    let copied = copy(graph, &mut factory, other)?;
    union(graph, base, &copied);
    Ok(())
}

/// `baseUnion`.
pub fn union(graph: &mut Graph, base: &mut Nfa, alternative: &Nfa) {
    for last in &alternative.finals {
        base.add_final(if *last == alternative.initial {
            base.initial
        } else {
            *last
        });
    }
    for (to, via) in graph.nodes[alternative.initial].out.0.clone() {
        graph.link(base.initial, to, &via);
    }
    graph.unlink_all_out(alternative.initial);
    reuse_finals(graph, base);
    merge_prefixes(graph, base);
    merge_suffixes(graph, base);
}

/// `baseOptimizationReuseFinalStates`.
pub fn reuse_finals(graph: &mut Graph, base: &mut Nfa) {
    if base.finals.len() < 2 {
        return;
    }
    let mut reusable: Vec<State> = base
        .finals
        .iter()
        .copied()
        .filter(|last| *last != base.initial && graph.nodes[*last].out.is_empty())
        .collect();
    if reusable.len() < 2 {
        return;
    }
    let master = reusable.pop().unwrap_or(base.initial);
    for removed in reusable {
        base.delete_final(removed);
        for (from, via) in graph.nodes[removed].inc.0.clone() {
            graph.nodes[from].out.delete(removed);
            graph.link(from, master, &via);
        }
    }
}

fn merge_prefixes(graph: &mut Graph, base: &mut Nfa) {
    let mut prefixes = vec![base.initial];
    while let Some(node) = prefixes.pop() {
        if graph.nodes[node].out.len() < 2 {
            continue;
        }
        let mut candidates: Vec<State> = graph.nodes[node]
            .out
            .keys()
            .into_iter()
            .filter(|to| graph.nodes[*to].inc.len() == 1)
            .collect();
        while candidates.len() >= 2 {
            let current = candidates.pop().unwrap_or(node);
            let current_set = graph.nodes[node].out.get(current).cloned();
            for index in 0..candidates.len() {
                let other = candidates[index];
                let other_final = base.is_final(other);
                if graph.nodes[node].out.get(other).cloned() == current_set && other_final == base.is_final(current) {
                    for (to, via) in graph.nodes[other].out.0.clone() {
                        graph.link(current, to, &via);
                        graph.unlink(other, to);
                    }
                    graph.unlink(node, other);
                    if other_final {
                        base.delete_final(other);
                    }
                    candidates.swap_remove(index);
                    prefixes.push(current);
                    break;
                }
            }
        }
    }
}

fn merge_suffixes(graph: &mut Graph, base: &mut Nfa) {
    let mut suffixes: Vec<State> = base
        .finals
        .iter()
        .copied()
        .filter(|last| graph.nodes[*last].out.is_empty())
        .collect();
    while let Some(node) = suffixes.pop() {
        if graph.nodes[node].inc.len() < 2 {
            continue;
        }
        let mut candidates: Vec<State> = graph.nodes[node]
            .inc
            .keys()
            .into_iter()
            .filter(|from| graph.nodes[*from].out.len() == 1)
            .collect();
        while candidates.len() >= 2 {
            let current = candidates.pop().unwrap_or(node);
            let current_set = graph.nodes[node].inc.get(current).cloned();
            for index in 0..candidates.len() {
                let other = candidates[index];
                let other_final = base.is_final(other);
                if graph.nodes[node].inc.get(other).cloned() == current_set && other_final == base.is_final(current) {
                    for (from, via) in graph.nodes[other].inc.0.clone() {
                        graph.link(from, current, &via);
                        graph.unlink(from, other);
                    }
                    graph.unlink(other, node);
                    if other_final {
                        base.delete_final(other);
                    }
                    candidates.swap_remove(index);
                    suffixes.push(current);
                    break;
                }
            }
        }
    }
}
