//! Which pairs of the search are copies. The caller judges a kept pair itself and may still find that it is none, but a
//! dropped pair is never a copy.
pub(crate) mod align;
mod logic;
pub(crate) mod meaning;
mod place;
mod runs;
#[cfg(test)]
mod tests;

use super::search::{Listed, Prepared};
use super::text::compare_text;
use super::tree::Tree;
use align::Alignment;
use place::Side;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap, HashSet};

const MIN_SHARED: usize = 30;
const MIN_SHARED_PERCENT: usize = 80;

fn covers(shared: usize, side: &Side) -> bool {
    shared * 100 >= MIN_SHARED_PERCENT * side.size
}

fn may_have_proof(left: &Side, right: &Side) -> bool {
    let are_large = left.size >= MIN_SHARED && right.size >= MIN_SHARED;
    are_large && left.logic.may_equal(&right.logic)
}

/// The laid over trees when they are the same but for a few values.
fn whole<'s>(left: &'s Side, right: &'s Side) -> Option<Alignment<'s>> {
    let mut alignment = Alignment::new([left, right]);
    let is_aligned = alignment.trees([0, 0]).is_ok();
    let shared = alignment.shared;
    (is_aligned && shared >= MIN_SHARED && covers(shared, left) && covers(shared, right)).then_some(alignment)
}

fn may_copy(left: &Side, right: &Side) -> bool {
    whole(left, right).is_some() || may_have_proof(left, right) || runs::share_a_run(left, right)
}

fn may_copy_inlined(left: &Side, right: &Side) -> bool {
    whole(left, right).is_some_and(|alignment| !alignment.has_holes()) || may_have_proof(left, right)
}

struct Judge<'s> {
    sides: &'s [Option<Side>],
    /// The function with its helpers' code in place of the calls, by the function.
    variants: HashMap<usize, usize>,
    is_variant: HashSet<usize>,
}

impl Judge<'_> {
    fn keeps(&self, among_functions: bool, pair: [usize; 2]) -> bool {
        if among_functions {
            return self.is_copy(pair);
        }
        pair.iter().any(|at| self.is_variant.contains(at)) && self.is_inlined_copy(pair)
    }

    /// Both sides in the order in which the caller lays them over each other.
    fn sides(&self, pair: [usize; 2]) -> [&Side; 2] {
        let [left, right] = pair.map(|at| self.sides[at].as_ref().expect("a side for each paired function"));
        if compare_text(&left.exact, &right.exact).is_gt() {
            [right, left]
        } else {
            [left, right]
        }
    }

    fn is_copy(&self, pair: [usize; 2]) -> bool {
        let [left, right] = self.sides(pair);
        let variant = |at: usize| self.variants.get(&at).copied().unwrap_or(at);
        let inlined = pair.map(variant);
        may_copy(left, right) || (inlined != pair && self.is_inlined_copy(inlined))
    }

    fn is_inlined_copy(&self, pair: [usize; 2]) -> bool {
        let [left, right] = self.sides(pair);
        may_copy_inlined(left, right)
    }
}

/// The functions that decide between the same results as another one of their list.
fn deciding_alike(members: &[usize], sides: &[Option<Side>]) -> Vec<usize> {
    let mut groups: HashMap<_, Vec<usize>> = HashMap::new();
    for member in members {
        if let Some(key) = sides[*member].as_ref().and_then(|side| side.logic.key()) {
            groups.entry(key).or_default().push(*member);
        }
    }
    groups.into_values().filter(|group| group.len() > 1).flatten().collect()
}

fn sides_of(is_needed: &[bool], tree: &(dyn Fn(usize) -> Tree + Sync)) -> Vec<Option<Side>> {
    let side = |(at, is_needed): (usize, &bool)| is_needed.then(|| Side::of(tree(at)));
    let mut sides: Vec<Option<Side>> = is_needed.par_iter().enumerate().map(side).collect();
    let mut numbers = HashMap::new();
    for side in sides.iter_mut().flatten() {
        side.number(&mut numbers);
    }
    sides
}

/// The variant of each function that has a large one, from the lists that offer it before the function.
fn variants_of(prepared: &[Prepared], lists: &[Vec<Vec<usize>>]) -> HashMap<usize, usize> {
    let offered = lists.iter().flatten().filter_map(|options| match options[..] {
        [variant, function] if prepared[variant].large() => Some((function, variant)),
        _ => None,
    });
    offered.collect()
}

/// The pairs of the lists that may be copies, and which trees the caller reads to judge them: those of the pairs, and of
/// the functions that decide between the same results, which it pairs up itself. The first list holds the functions. The
/// caller reads the others only for the variants they offer. A function and its variant stand for each other, so both are
/// read or neither is.
pub fn copies(
    prepared: &[Prepared],
    lists: &[Vec<Vec<usize>>],
    found: Vec<Listed>,
    tree: &(dyn Fn(usize) -> Tree + Sync),
) -> (Vec<bool>, Vec<Listed>) {
    let variants = variants_of(prepared, lists);
    let mut is_needed: Vec<bool> = prepared.iter().map(|unit| unit.decides).collect();
    for (members, pairs) in &found {
        for at in pairs
            .iter()
            .flat_map(|(first, second)| [members[*first], members[*second]])
        {
            is_needed[at] = true;
            variants
                .get(&at)
                .into_iter()
                .for_each(|variant| is_needed[*variant] = true);
        }
    }
    let judge = Judge {
        sides: &sides_of(&is_needed, tree),
        is_variant: variants.values().copied().collect(),
        variants,
    };
    let mut is_read = vec![false; prepared.len()];
    let mut kept = Vec::new();
    for (at, (members, pairs)) in found.into_iter().enumerate() {
        let pairs: BTreeSet<(usize, usize)> = (pairs.into_par_iter())
            .filter(|(first, second)| judge.keeps(at == 0, [members[*first], members[*second]]))
            .collect();
        let paired = pairs
            .iter()
            .flat_map(|(first, second)| [members[*first], members[*second]]);
        for member in paired.chain(deciding_alike(&members, judge.sides)) {
            is_read[member] = true;
        }
        kept.push((members, pairs));
    }
    for options in lists.iter().flatten() {
        if options.iter().any(|at| is_read[*at]) {
            options.iter().for_each(|at| is_read[*at] = true);
        }
    }
    (is_read, kept)
}
