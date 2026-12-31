mod hashes;
mod similarity;

use crate::near::canonical::canonical_tree;
use crate::near::keys::{ABSTRACT, digest, key_of};
use crate::near::text::{mapped_surrogates, without_lone};
use crate::near::tree::{RawNode, Tree, is_jump, pre_order, size_of, write_json};
use hashes::{skeleton_key, statement_hashes, token_label};
pub use similarity::partner_limit;
use similarity::{Searchable, candidate_pairs, searchable};
use std::collections::{BTreeSet, HashMap};

pub const MIN_RUN_NODES: usize = 30;
const MIN_CHOICES: usize = 2;

/// The functions of one list, and the pairs of places in it that may be copies.
pub type Listed = (Vec<usize>, BTreeSet<(usize, usize)>);

#[derive(Default)]
pub struct Prepared {
    pub size: usize,
    /// The function may decide between results, so its logic is compared with that of every other one.
    pub decides: bool,
    labels: Vec<String>,
    skeleton: String,
    hashes: Vec<(bool, u32, u32)>,
}

impl Prepared {
    pub fn large(&self) -> bool {
        self.size >= MIN_RUN_NODES
    }
}

/// The most guards that a reading of the function can find: the `if`s of its body that leave it, and the
/// conditions of the value it returns last.
fn choices_of(function: &Tree) -> usize {
    let Some(body) = function.children.get(2) else { return 0 };
    let leaves = |statement: &&Tree| {
        statement.is("if") && statement.child(2).is("none") && is_jump(statement.child(1).children.last())
    };
    let mut choices = body.children.iter().filter(leaves).count();
    let mut returned = body
        .children
        .last()
        .filter(|last| last.is("return"))
        .map(|last| last.child(0));
    while let Some(value) = returned.filter(|value| value.is("conditional")) {
        choices += 1;
        returned = Some(value.child(2));
    }
    choices
}

pub fn prepare(original: Tree) -> Prepared {
    let tree = canonical_tree(original).tree;
    let size = size_of(&tree);
    if size < MIN_RUN_NODES {
        return Prepared {
            size,
            ..Prepared::default()
        };
    }
    let mut nodes = Vec::new();
    pre_order(&tree, &mut nodes);
    let labels = nodes
        .into_iter()
        .filter(|node| !node.is("none"))
        .map(|node| token_label(node))
        .collect();
    Prepared {
        size,
        decides: choices_of(&tree) >= MIN_CHOICES,
        labels,
        skeleton: without_lone(&skeleton_key(&tree)).into_owned(),
        hashes: statement_hashes(&tree).into_iter().collect(),
    }
}

/// The fields of the JSON object that tells the caller how the search read a tree.
pub fn answer(original: Tree) -> String {
    let canonical = canonical_tree(original);
    let plain = if canonical.rewritten {
        &canonical.original
    } else {
        &canonical.tree
    };
    let (size, rewritten) = (size_of(&canonical.tree), canonical.rewritten);
    let key = digest(&key_of(plain, &ABSTRACT));
    let mut line = format!("\"size\":{size},\"rewritten\":{rewritten},\"plainKey\":\"{key}\",\"tree\":");
    write_json(&mut line, &canonical.tree);
    line
}

pub fn parse_tree(line: &str) -> Result<Tree, serde_json::Error> {
    read_tree(&mapped_surrogates(line))
}

/// The tree of its JSON, in which no half of a surrogate pair stands alone.
pub fn read_tree(json: &str) -> Result<Tree, serde_json::Error> {
    let mut input = serde_json::Deserializer::from_str(json);
    input.disable_recursion_limit();
    let raw: RawNode = serde::Deserialize::deserialize(&mut input)?;
    input.end()?;
    Ok(crate::near::tree::normalized(raw))
}

pub fn searchables(prepared: &mut [Prepared]) -> Vec<Option<Searchable>> {
    let mut vocabulary: HashMap<String, u32> = HashMap::new();
    prepared
        .iter_mut()
        .map(|unit| {
            if !unit.large() {
                return None;
            }
            let tokens = std::mem::take(&mut unit.labels)
                .into_iter()
                .map(|label| {
                    let next = u32::try_from(vocabulary.len()).expect("vocabulary");
                    *vocabulary.entry(label).or_insert(next)
                })
                .collect();
            let hashes = std::mem::take(&mut unit.hashes);
            Some(searchable(tokens, std::mem::take(&mut unit.skeleton), hashes))
        })
        .collect()
}

pub fn list_pairs(choices: &[Vec<usize>], units: &[Option<Searchable>]) -> Listed {
    let members: Vec<usize> = choices
        .iter()
        .filter_map(|options| {
            options
                .iter()
                .copied()
                .find(|index| units.get(*index).is_some_and(Option::is_some))
        })
        .collect();
    let listed: Vec<&Searchable> = members
        .iter()
        .map(|index| units[*index].as_ref().expect("large unit"))
        .collect();
    let pairs = candidate_pairs(&listed);
    (members, pairs)
}
