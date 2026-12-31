//! The findings of the near-duplicate search (`near-duplicate-findings`): every pair the search and the logic groups
//! offer, judged in full.
mod align;
mod context;
mod describe;
mod logic;
mod proof;
mod verdict;

use crate::near::canonical::canonical_tree;
use crate::near::inline::{Helpers, Labelled};
use crate::near::judge::meaning::is_unlike;
use crate::near::keys::{ABSTRACT, EXACT, key_of};
use crate::near::search;
use crate::near::tree::{Node, Tree, compare_text, pre_order};
pub(crate) use align::Hole;
pub(crate) use describe::Finding;
use logic::logic_key;
use proof::{inlined_proof, proof_of};
use rayon::prelude::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Write;

#[derive(Deserialize)]
pub(crate) struct RawUnit {
    pub(crate) id: String,
    pub(crate) file: String,
    pub(crate) name: String,
    #[serde(rename = "final", default)]
    pub(crate) is_final: bool,
}

pub(crate) struct Prepared {
    id: String,
    file: String,
    tree: Tree,
    rewritten: bool,
    plain_key: String,
}

/// The digest of a key, whose values escape every lone surrogate, so that no character stands for one.
fn sha(key: &str) -> String {
    Sha256::digest(key.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn prepared(unit: &RawUnit, tree: Tree) -> Prepared {
    let canonical = canonical_tree(tree);
    let plain = if canonical.rewritten {
        &canonical.original
    } else {
        &canonical.tree
    };
    Prepared {
        id: unit.id.clone(),
        file: unit.file.clone(),
        plain_key: sha(&key_of(plain, &ABSTRACT)),
        rewritten: canonical.rewritten,
        tree: canonical.tree,
    }
}

pub(crate) fn input_problem(problem: impl std::fmt::Display) -> ! {
    crate::cli::fail(&format!("near-duplicate input: {problem}"))
}

pub(crate) fn parsed(lines: &[&str]) -> Vec<Tree> {
    lines
        .par_iter()
        .map(|line| search::parse_tree(line).unwrap_or_else(|problem| input_problem(problem)))
        .collect()
}

/// The pairs of one list of functions: what the token search found and what the logic groups add.
fn pairs_of<'p>(list: &[&'p Prepared], found: BTreeSet<(usize, usize)>) -> Vec<[&'p Prepared; 2]> {
    let mut groups: HashMap<Vec<String>, Vec<usize>> = HashMap::new();
    let keys: Vec<Option<Vec<String>>> = list.par_iter().map(|unit| logic_key(&unit.file, &unit.tree)).collect();
    for (at, key) in keys.into_iter().enumerate() {
        if let Some(key) = key {
            groups.entry(key).or_default().push(at);
        }
    }
    let mut pairs = found;
    for group in groups.into_values().filter(|group| group.len() > 1) {
        let limit = search::partner_limit(group.len());
        for (at, first) in group.iter().enumerate() {
            pairs.extend(group.iter().skip(at + 1).take(limit).map(|second| (*first, *second)));
        }
    }
    pairs
        .into_iter()
        .map(|(first, second)| [list[first], list[second]])
        .collect()
}

fn oriented<'p>([left, right]: [&'p Prepared; 2]) -> [&'p Prepared; 2] {
    let order = compare_text(&key_of(&left.tree, &EXACT), &key_of(&right.tree, &EXACT))
        .then_with(|| compare_text(&left.id, &right.id));
    if order.is_gt() { [right, left] } else { [left, right] }
}

fn placed<'t>(tree: &'t Tree) -> impl Iterator<Item = &'t Tree> {
    let mut nodes = Vec::new();
    pre_order(tree, &mut nodes);
    nodes.into_iter().filter(|node| node.item.is_some())
}

fn own_name(node: &Node) -> &str {
    let value = node.value.as_deref().unwrap_or("");
    if !node.is("name") {
        return value;
    }
    crate::near::judge::meaning::own_name(node)
}

/// Whether a name of one side means another item than every name like it on the other.
fn names_unlike_items(left: &Tree, right: &Tree) -> bool {
    let mut known: HashMap<&str, Vec<&Tree>> = HashMap::new();
    for node in placed(left) {
        known.entry(own_name(node)).or_default().push(node);
    }
    placed(right).any(|node| {
        known
            .get(own_name(node))
            .is_some_and(|others| others.iter().all(|other| is_unlike(node, other)))
    })
}

fn pair_ids(pair: &[&Prepared; 2]) -> String {
    format!("{}\n{}", pair[0].id, pair[1].id)
}

pub(crate) fn found_in(units: &[RawUnit], parsed: &[Tree]) -> Vec<Finding> {
    let labelled: Vec<Labelled> = units
        .iter()
        .zip(parsed)
        .map(|(unit, tree)| Labelled {
            file: &unit.file,
            name: &unit.name,
            is_final: unit.is_final,
            tree,
        })
        .collect();
    let helpers = Helpers::of(labelled.iter().map(|unit| Labelled {
        file: unit.file,
        name: unit.name,
        is_final: unit.is_final,
        tree: unit.tree,
    }));
    let inlined: Vec<Option<Tree>> = labelled.par_iter().map(|function| helpers.inlined(function)).collect();
    let mut order: Vec<usize> = (0..units.len()).collect();
    order.sort_by(|left, right| compare_text(&units[*left].id, &units[*right].id));
    let originals: Vec<Tree> = order.iter().map(|at| parsed[*at].clone()).collect();
    let varied: Vec<(usize, Tree)> = order
        .iter()
        .enumerate()
        .filter_map(|(place, at)| Some((place, inlined[*at].clone()?)))
        .collect();
    let all: Vec<(&RawUnit, Tree)> = order
        .iter()
        .zip(originals)
        .map(|(at, tree)| (&units[*at], tree))
        .chain(varied.iter().map(|(place, tree)| (&units[order[*place]], tree.clone())))
        .collect();
    let mut searched: Vec<search::Prepared> = all.par_iter().map(|(_, tree)| search::prepare(tree.clone())).collect();
    let searchable = search::searchables(&mut searched);
    let ready: Vec<Option<Prepared>> = all
        .into_par_iter()
        .zip(searched.par_iter())
        .map(|((unit, tree), read)| read.large().then(|| prepared(unit, tree)))
        .collect();
    let variant_at: HashMap<usize, usize> = varied
        .iter()
        .enumerate()
        .map(|(index, (place, _))| (*place, order.len() + index))
        .collect();
    let lists = [
        (0..order.len()).map(|at| vec![at]).collect::<Vec<_>>(),
        (0..order.len())
            .map(|at| vec![variant_at.get(&at).copied().unwrap_or(at), at])
            .collect(),
    ];
    let [direct, mixed] = lists.map(|choices| {
        let (members, found) = search::list_pairs(&choices, &searchable);
        let list: Vec<&Prepared> = members.iter().filter_map(|at| ready[*at].as_ref()).collect();
        (list, found)
    });
    let variants: HashSet<&str> = varied
        .iter()
        .enumerate()
        .filter(|(index, _)| ready[order.len() + index].is_some())
        .map(|(_, (place, _))| units[order[*place]].id.as_str())
        .collect();
    let direct = pairs_of(&direct.0, direct.1);
    let seen: HashSet<String> = direct.iter().map(pair_ids).collect();
    let variant_of: HashMap<&str, &Prepared> = ready[order.len()..]
        .iter()
        .flatten()
        .map(|unit| (unit.id.as_str(), unit))
        .collect();
    let mut found: Vec<Finding> = direct
        .par_iter()
        .filter_map(|pair| {
            proof_of(*pair).or_else(|| {
                let sides = pair.map(|unit| variant_of.get(unit.id.as_str()).copied().unwrap_or(unit));
                let is_inlined = !std::ptr::eq(sides[0], pair[0]) || !std::ptr::eq(sides[1], pair[1]);
                if is_inlined { inlined_proof(sides) } else { None }
            })
        })
        .collect();
    if !variants.is_empty() {
        let extra = pairs_of(&mixed.0, mixed.1);
        found.par_extend(
            extra
                .par_iter()
                .filter(|pair| !seen.contains(&pair_ids(pair)))
                .filter(|pair| pair.iter().any(|unit| variants.contains(unit.id.as_str())))
                .filter_map(|pair| inlined_proof(*pair)),
        );
    }
    found.sort_by(|left, right| compare_text(&left.identity, &right.identity));
    found
}

/// The finding of two functions that one function can replace as they stand: proved by alignment alone, whole.
pub(crate) fn whole_match(left: &Prepared, right: &Prepared) -> Option<Finding> {
    let pair = oriented([left, right]);
    let (state, template) = align::align_trees(&pair[0].tree, &pair[1].tree);
    let verdict = verdict::whole(&pair[0].tree, &pair[1].tree, &state)?;
    Some(describe::describe(&describe::Described {
        verdict,
        pair,
        state: &state,
        template: &template,
        run: None,
        proof: None,
    }))
}

/// Each input line is a unit's `{"id","file","name","final"}`, then on the next line its tree. Each output line is a
/// finding.
pub fn near_duplicate_findings(args: &[String]) {
    let (input, out) = crate::cli::in_and_out("near-duplicate-findings", args);
    let text = crate::cli::args::read(&input);
    let mut lines = text.lines();
    let mut units = Vec::new();
    let mut trees = Vec::new();
    while let Some(header) = lines.next() {
        units.push(serde_json::from_str::<RawUnit>(header).unwrap_or_else(|problem| input_problem(problem)));
        trees.push(lines.next().unwrap_or_else(|| input_problem("a unit without a tree")));
    }
    let found = found_in(&units, &parsed(&trees));
    let mut sink = crate::cli::args::sink(Some(&out));
    for finding in found {
        writeln!(sink, "{}", finding.line()).expect("write");
    }
    sink.flush().expect("write");
}
