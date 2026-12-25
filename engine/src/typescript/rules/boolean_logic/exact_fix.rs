//! `exactFixText` of `shared/logic/fixes/exact-fix.mts`: the source text of a simpler form, built from the source
//! of the original leaves, when every leaf traces back to one original leaf and the operands with effects stay
//! the same ones, in the same order.
use crate::typescript::rules::logic_terms::print::print_with;
use crate::typescript::rules::logic_terms::purity::is_side_effect_free;
use crate::typescript::rules::logic_terms::{Term, is_statement, key};
use std::collections::{HashMap, HashSet};

fn nodes_of<'t>(root: &'t Term, found: &mut Vec<&'t Term>) {
    found.push(root);
    root.children.iter().for_each(|child| nodes_of(child, found));
}

fn inside(node: &Term, (start, end): (u32, u32)) -> bool {
    node.range.is_some_and(|(from, to)| from >= start && to <= end)
}

fn identity(node: &Term, keyed: &str) -> Option<String> {
    node.range.map(|(start, end)| format!("{start}:{end} {keyed}"))
}

fn is_atom(node: &Term) -> bool {
    (!is_statement(node) || node.children.is_empty())
        && !is_side_effect_free(node, false)
        && node.children.iter().all(|child| is_side_effect_free(child, false))
}

struct Originals<'t> {
    nodes: Vec<&'t Term>,
    keys: Vec<String>,
    by_identity: HashMap<String, usize>,
}

impl<'t> Originals<'t> {
    fn of(nodes: Vec<&'t Term>) -> Originals<'t> {
        let keys: Vec<String> = nodes.iter().map(|node| key(node)).collect();
        let mut by_identity = HashMap::new();
        for (index, node) in nodes.iter().enumerate() {
            if let Some(identity) = identity(node, &keys[index]) {
                by_identity.insert(identity, index);
            }
        }
        Originals {
            nodes,
            keys,
            by_identity,
        }
    }

    /// The original node a node of the form stands for: the one at its range with its key, else the only one
    /// with its key.
    fn resolve(&self, node: &Term) -> Option<usize> {
        let keyed = key(node);
        if let Some(exact) = identity(node, &keyed).and_then(|identity| self.by_identity.get(&identity)) {
            return Some(*exact);
        }
        let mut same = self
            .keys
            .iter()
            .enumerate()
            .filter(|(_, original)| **original == keyed)
            .map(|(index, _)| index);
        match (same.next(), same.next()) {
            (Some(only), None) => Some(only),
            _ => None,
        }
    }
}

pub fn exact_fix_text(root: &Term, form: &Term, source: &str) -> Option<String> {
    let mut form_nodes = Vec::new();
    nodes_of(form, &mut form_nodes);
    let form_range = form.range?;
    let mut all = Vec::new();
    nodes_of(root, &mut all);
    let originals = Originals::of(all.into_iter().filter(|node| inside(node, form_range)).collect());
    if form_nodes.iter().any(|node| matches!(node.kind, "if" | "block")) {
        return None;
    }
    let resolved: Vec<Option<usize>> = form_nodes.iter().map(|node| originals.resolve(node)).collect();
    let mut texts: HashMap<*const Term, &str> = HashMap::new();
    for (node, original) in form_nodes.iter().zip(&resolved) {
        if !node.children.is_empty() {
            continue;
        }
        let original = originals.nodes[(*original)?];
        if !original.children.is_empty() {
            return None;
        }
        let (start, end) = original.range?;
        texts.insert(
            std::ptr::from_ref::<Term>(*node),
            source.get(start as usize..end as usize)?,
        );
    }
    let atoms: Vec<usize> = (0..originals.nodes.len())
        .filter(|index| is_atom(originals.nodes[*index]))
        .collect();
    let wanted: HashSet<usize> = atoms.iter().copied().collect();
    let kept: Vec<usize> = resolved
        .into_iter()
        .flatten()
        .filter(|index| wanted.contains(index))
        .collect();
    if kept != atoms {
        return None;
    }
    Some(print_with(form, &|node| {
        texts.get(&std::ptr::from_ref::<Term>(node)).map(ToString::to_string)
    }))
}
