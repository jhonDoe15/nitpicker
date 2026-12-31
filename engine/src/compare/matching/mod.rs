//! The matching of what has no exact counterpart, in the order it is tried.
pub mod anchored;
pub mod near;
pub mod occurrences;
pub mod similar;

use super::flow::{self, Context, Entry, Present};
use std::collections::HashSet;

pub struct Pair {
    pub head: Entry,
    pub base: usize,
}

/// The new findings of `present` that have no base finding of the same identity, as they were reported.
fn without_base(present: &Present) -> Vec<Entry> {
    present.new.iter().filter(|entry| present.is_without_base(entry)).cloned().collect()
}

pub fn similar_and_renamed(context: &Context, present: &mut Present, base: Vec<usize>) -> Vec<usize> {
    let similar = similar::matches(context, &present.new, &base);
    let (matched, unmatched): (Vec<Entry>, Vec<Entry>) =
        std::mem::take(&mut present.new).into_iter().partition(|entry| similar.head.contains(&entry.head));
    present.new = unmatched;
    present.unchanged.extend(matched);
    let base: Vec<usize> = base.into_iter().filter(|at| !similar.base.contains(at)).collect();
    let renamed: Vec<Entry> = (without_base(present).into_iter())
        .filter(|entry| context.head[entry.head].ratchet.is_none())
        .collect();
    let pairs = anchored::moved_messages(context, renamed, &base);
    let (base, _) = flow::settle(context, present, pairs, base);
    let pairs = near::matches(context, &base, without_base(present));
    flow::settle(context, present, pairs, base).0
}

pub fn anchored_and_moved(
    context: &Context,
    present: &mut Present,
    base: Vec<usize>,
) -> (Vec<usize>, Vec<Entry>) {
    let head = without_base(present);
    let mut pairs = anchored::matches(context, &head, &base);
    let taken_head: HashSet<usize> = pairs.iter().map(|pair| pair.head.head).collect();
    let taken_base: HashSet<usize> = pairs.iter().map(|pair| pair.base).collect();
    let head: Vec<Entry> = head.into_iter().filter(|entry| !taken_head.contains(&entry.head)).collect();
    let left: Vec<usize> = base.iter().copied().filter(|at| !taken_base.contains(at)).collect();
    pairs.extend(anchored::moved(context, head, &left));
    flow::settle(context, present, pairs, base)
}
