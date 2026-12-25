//! `no-filtered-positional-pairing` (#2129): a list that was filtered, paired by position with one that was not:
//! zipped, indexed with one index, or indexed with a position found in the other.
use super::passes::recorded::{Filled, filled, left_out_ends};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{Origin, View, arguments, bound, callee, calls, collection, in_test, origin, receiver, report};
use std::collections::HashSet;

pub const ID: &str = "no-filtered-positional-pairing";
const FILTERS: &[&str] = &["filter", "filter_map", "skip_while", "take_while", "dedup", "dedup_by_key"];
const ITERATES: &[&str] = &["iter", "iter_mut", "into_iter", "drain", "chars", "lines", "keys", "values"];
pub const DROPS: &[&str] = &["retain", "retain_mut", "dedup", "dedup_by_key", "dedup_by", "remove", "swap_remove", "truncate"];

const RESIZES: &[&str] =
    &["pop", "pop_front", "pop_back", "drain", "split_off", "clear", "push", "extend", "append", "insert"];
const PICKS: &[&str] =
    &["next", "find", "find_map", "nth", "last", "first", "get", "max", "min", "max_by_key", "min_by_key", "reduce"];
const JOINS: &[&str] = &["flatten", "concat", "join"];

pub struct FilteredPositionalPairing;

/// The names a function binds, which of them hold a filtered list, and the value each `let` was set from.
fn lists(view: &View, function: u32) -> (HashSet<String>, HashSet<String>, Vec<(String, String)>) {
    let (mut filtered, mut locals, mut derived) = (HashSet::new(), HashSet::new(), Vec::new());
    for node in view.below(function) {
        match view.kind(node) {
            "let_declaration" => {
                let (Some(pattern), Some(value)) = (view.field(node, "pattern"), view.field(node, "value")) else { continue };
                for name in bound(view, pattern) {
                    let names: Vec<&str> = list_calls(view, value).into_iter().filter_map(|call| callee(view, call)).collect();
                    if names.contains(&"collect") && names.iter().any(|name| FILTERS.contains(name)) {
                        filtered.insert(name.clone());
                    }
                    derived.push((name.clone(), view.text(value).to_string()));
                    locals.insert(name);
                }
            }
            "parameter" => {
                if let Some(pattern) = view.field(node, "pattern") {
                    locals.extend(bound(view, pattern));
                }
            }
            "call_expression" if callee(view, node).is_some_and(|name| DROPS.contains(&name)) => {
                if let Some(on) = receiver(view, node).filter(|on| view.kind(*on) == "identifier") {
                    filtered.insert(view.text(on).to_string());
                }
            }
            _ => {}
        }
    }
    (filtered, locals, derived)
}

/// The calls that decide the entries of the list `value` builds: not those in a `map` closure over an iterator,
/// which only change what one entry holds.
fn list_calls(view: &View, value: u32) -> Vec<u32> {
    let per_entry = |call: u32| {
        let mut at = call;
        while at != value {
            let Some(outer) = view.parent(at) else { return false };
            if view.kind(at) == "closure_expression" {
                let owner = view.parent(outer).filter(|owner| view.kind(*owner) == "call_expression");
                if owner.is_some_and(|owner| maps_each_entry(view, owner, value)) {
                    return true;
                }
            }
            at = outer;
        }
        false
    };
    calls(view, value).into_iter().filter(|call| !per_entry(*call)).collect()
}

/// Whether `map` is over the entries of an iterator and the chain up to `value` keeps one entry for each: an
/// option picked from an iterator has one value, and a later `flatten` spreads what the closure kept.
fn maps_each_entry(view: &View, map: u32, value: u32) -> bool {
    let entries = chain_names(view, map).skip(1).take_while(|name| !PICKS.contains(name)).any(|name| ITERATES.contains(&name));
    let regrouped = chain_names(view, value)
        .take_while(|name| *name != "map")
        .any(|name| PICKS.contains(&name) || JOINS.contains(&name));
    callee(view, map) == Some("map") && entries && !regrouped
}

/// Whether the chain a call ends starts an iterator.
fn iterates(view: &View, chain: u32) -> bool {
    chain_names(view, chain).any(|name| ITERATES.contains(&name))
}

/// The names of the chain's own calls, the last one first.
fn chain_names<'f, 'v>(view: &'v View<'f>, chain: u32) -> impl Iterator<Item = &'f str> + 'v {
    let call = |node: u32| (view.kind(node) == "call_expression").then_some(node);
    std::iter::successors(call(chain), move |at| receiver(view, *at).and_then(call)).map(|at| callee(view, at).unwrap_or_default())
}

struct Scope {
    filtered: HashSet<String>,
    locals: HashSet<String>,
    derived: Vec<(String, String)>,
}

impl Scope {
    /// Whether the list `name` was made from `other`, directly or through other `let`s.
    fn made_from(&self, name: &str, other: &str) -> bool {
        let mut seen: HashSet<&str> = HashSet::from([name]);
        let mut open = vec![name];
        while let Some(current) = open.pop() {
            for (bound, value) in self.derived.iter().filter(|(bound, _)| bound == current) {
                for word in value.split(|letter: char| !letter.is_alphanumeric() && letter != '_') {
                    if word == other {
                        return true;
                    }
                    if word != bound && self.locals.contains(word) && seen.insert(word) {
                        open.push(word);
                    }
                }
            }
        }
        false
    }

    /// Whether `a` and `b` are a filtered and an unfiltered list that do not come one from the other.
    fn mismatched(&self, a: &str, b: &str) -> bool {
        let from = |name: &str, other: &str| self.made_from(name, other);
        let one = |filtered: &str, other: &str| self.filtered.contains(filtered) && !self.filtered.contains(other) && self.locals.contains(other);
        a != b && (one(a, b) || one(b, a)) && !from(a, b) && !from(b, a)
    }
}

fn zips(view: &View, scope: &Scope, function: u32, out: &mut Vec<Finding>) {
    for call in calls(view, function).into_iter().filter(|call| callee(view, *call) == Some("zip")) {
        let given = arguments(view, call);
        let (first, second) = match (receiver(view, call), given.as_slice()) {
            (Some(on), [other]) => (collection(view, on), collection(view, *other)),
            (None, [a, b]) => (collection(view, *a), collection(view, *b)),
            _ => continue,
        };
        let chained = receiver(view, call).is_some_and(|on| filters_in(view, on)) != given.first().is_some_and(|other| filters_in(view, *other));
        let walked = filled_from(view, function, call, [first, second]);
        let shorter = walked == Some(Filled::Fewer);
        let uneven = scope.mismatched(first, second) && !nothing_left_out(view, function, call, [first, second]);
        let apart = shorter || uneven && walked.is_none() || given.len() == 1 && chained;
        if apart && !lengths_checked(view, function, call, first, second) {
            let message = format!("`{first}` and `{second}` are zipped by position, but one of them was filtered and the other was not, so the pairs no longer line up: pair them before filtering, or filter the pairs.");
            report(view, call, ID, message, out);
        }
    }
}

/// How a loop over one of the lists fills the other before the pairing, when neither changes in between.
fn filled_from(view: &View, function: u32, pairing: u32, lists: [&str; 2]) -> Option<Filled> {
    let start = view.nodes[pairing as usize].start;
    let walks = view.below(function).filter(|node| view.kind(*node) == "for_expression");
    let before = walks.filter(|walk| view.nodes[*walk as usize].end <= start);
    let found = before.filter_map(|walk| {
        let walked = view.field(walk, "value").map(|value| collection(view, value))?;
        let other = if walked == lists[0] { lists[1] } else { lists[0] };
        let steady = !changed_between(view, function, view.nodes[walk as usize].end..start, lists);
        (lists.contains(&walked) && walked != other && steady)
            .then(|| filled(view, function, walk, other, pairing))
            .flatten()
    });
    found.last()
}

/// Whether one of the lists comes from a filter that writes down all it leaves out, in a list that ends the function
/// before the pairing when it is filled.
fn nothing_left_out(view: &View, function: u32, pairing: u32, lists: [&str; 2]) -> bool {
    let start = view.nodes[pairing as usize].start;
    let lets = view.below(function).filter(|node| view.kind(*node) == "let_declaration");
    lets.into_iter().any(|holder| {
        let names = view.field(holder, "pattern").map(|pattern| bound(view, pattern)).unwrap_or_default();
        let list = lists.into_iter().find(|list| names.iter().any(|name| name == list));
        let end = view.nodes[holder as usize].end;
        end <= start
            && list.is_some_and(|list| !changed_between(view, function, end..start, [list, list]))
            && view.field(holder, "value").is_some_and(|value| left_out_ends(view, value, pairing))
    })
}

/// Whether an iterator chain filters on the way: `a.iter().filter(..)`, the chain's own calls only. A chain that
/// does not start an iterator (`option.filter(..)`) is not one.
fn filters_in(view: &View, chain: u32) -> bool {
    iterates(view, chain) && chain_names(view, chain).any(|name| FILTERS.contains(&name))
}

/// Whether, before `at`, an `if a.len() != b.len()` leaves the block around it, so both lists have the same length.
fn lengths_checked(view: &View, function: u32, at: u32, a: &str, b: &str) -> bool {
    view.below(function).filter(|node| view.kind(*node) == "if_expression").any(|check| {
        let mut outer = view.parent(check);
        if outer.is_some_and(|node| view.kind(node) == "expression_statement") {
            outer = outer.and_then(|node| view.parent(node));
        }
        let Some(block) = outer.filter(|node| view.kind(*node) == "block") else { return false };
        let (block, end, start) = (&view.nodes[block as usize], view.nodes[check as usize].end, view.nodes[at as usize].start);
        let covers = end <= start && start < block.end;
        let leaves = view.field(check, "consequence").and_then(|then| view.children(then).last().copied()).is_some_and(|last| leaves(view, last));
        let differ = view.field(check, "condition").is_some_and(|condition| lengths_differ(view, condition, a, b));
        covers && leaves && differ && !changed_between(view, function, end..start, [a, b])
    })
}

/// Whether one of the lists is bound again, assigned or resized in the bytes `span`.
fn changed_between(view: &View, function: u32, span: std::ops::Range<usize>, lists: [&str; 2]) -> bool {
    let is_list = |node: u32| lists.contains(&view.text(node));
    view.below(function).filter(|node| span.contains(&view.nodes[*node as usize].start)).any(|node| match view.kind(node) {
        "let_declaration" => view
            .field(node, "pattern")
            .is_some_and(|pattern| bound(view, pattern).iter().any(|name| lists.contains(&name.as_str()))),
        "assignment_expression" => view.field(node, "left").is_some_and(is_list),
        "call_expression" => {
            let resizes = callee(view, node).is_some_and(|name| DROPS.contains(&name) || RESIZES.contains(&name));
            resizes && receiver(view, node).is_some_and(is_list)
        }
        _ => false,
    })
}

fn leaves(view: &View, statement: u32) -> bool {
    let inner = match view.kind(statement) {
        "expression_statement" => view.children(statement).first().copied().unwrap_or(statement),
        _ => statement,
    };
    let panics = view.kind(inner) == "macro_invocation" && ["panic!", "unreachable!"].iter().any(|name| view.text(inner).starts_with(name));
    matches!(view.kind(inner), "return_expression" | "break_expression" | "continue_expression") || panics
}

/// Whether `condition` holds whenever `a.len() != b.len()`: that comparison, alone or as a side of `||`.
fn lengths_differ(view: &View, condition: u32, a: &str, b: &str) -> bool {
    if view.kind(condition) == "parenthesized_expression" {
        return view.children(condition).first().is_some_and(|inner| lengths_differ(view, *inner, a, b));
    }
    let sides = view.children(condition);
    let (true, Some(left), Some(right)) = (view.kind(condition) == "binary_expression", sides.first(), sides.last()) else { return false };
    let operator = view.marks(condition);
    if operator == "||" {
        return lengths_differ(view, *left, a, b) || lengths_differ(view, *right, a, b);
    }
    let measured = |side: u32| {
        let length = view.kind(side) == "call_expression" && callee(view, side) == Some("len");
        length.then(|| receiver(view, side).map(|on| collection(view, on))).flatten()
    };
    let pair = (measured(*left), measured(*right));
    operator == "!=" && (pair == (Some(a), Some(b)) || pair == (Some(b), Some(a)))
}

/// The base name of `a[i]`, with the index text, when the base is a plain name.
fn indexed<'f>(view: &View<'f>, node: u32) -> Option<(&'f str, &'f str)> {
    let parts = view.children(node);
    let (base, index) = (*parts.first()?, *parts.get(1)?);
    (view.kind(base) == "identifier" && view.kind(index) == "identifier").then(|| (view.text(base), view.text(index)))
}

/// The list a position was found in, when the index was set from `list.iter().position(..)` or bound by a loop over
/// `list.iter().enumerate()`.
fn found_in<'f>(view: &View<'f>, used: u32, index: &str) -> Option<&'f str> {
    let Origin::Value(value) = origin(view, used, index) else { return None };
    let found = calls(view, value).into_iter().find(|call| matches!(callee(view, *call), Some("position" | "rposition" | "enumerate")))?;
    receiver(view, found).map(|on| collection(view, on))
}

fn indexes(view: &View, scope: &Scope, function: u32, out: &mut Vec<Finding>) {
    let seen: Vec<(&str, &str, u32)> = view.below(function).filter(|node| view.kind(*node) == "index_expression").filter_map(|node| indexed(view, node).map(|(base, index)| (base, index, node))).collect();
    let mut reported = HashSet::new();
    for (base, index, node) in &seen {
        let partner = seen.iter().find(|(other, same, _)| same == index && scope.mismatched(base, other)).map(|(other, _, _)| *other);
        if let Some(other) = partner.or_else(|| found_in(view, *node, index).filter(|other| scope.mismatched(base, other))) {
            if scope.filtered.contains(*base) || lengths_checked(view, function, *node, base, other) || !reported.insert(*node) {
                continue;
            }
            let message = format!("`{base}[{index}]` reads a position of `{other}`, but `{other}` was filtered and `{base}` was not, so the positions no longer line up: pair them before filtering.");
            report(view, *node, ID, message, out);
        }
    }
}

impl crate::engine::FileRule for FilteredPositionalPairing {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let functions: Vec<u32> = view.all().filter(|node| view.kind(*node) == "function_item" && !in_test(&view, *node)).collect();
        for function in functions {
            let (filtered, locals, derived) = lists(&view, function);
            let scope = Scope { filtered, locals, derived };
            zips(&view, &scope, function, out);
            if !scope.filtered.is_empty() {
                indexes(&view, &scope, function, out);
            }
        }
    }
}
