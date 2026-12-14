//! `no-filtered-positional-pairing` (#2129): a list that was filtered, paired by position with one that was not:
//! zipped, indexed with one index, or indexed with a position found in the other.
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{Origin, View, arguments, bound, callee, calls, collection, in_test, origin, receiver, report};
use std::collections::HashSet;

pub const ID: &str = "no-filtered-positional-pairing";
const FILTERS: &[&str] = &["filter", "filter_map", "skip_while", "take_while", "dedup", "dedup_by_key"];
const ITERATES: &[&str] = &["iter", "iter_mut", "into_iter", "drain", "chars", "lines", "keys", "values"];
const DROPS: &[&str] = &["retain", "retain_mut", "dedup", "dedup_by_key", "dedup_by", "remove", "swap_remove", "truncate"];

pub struct FilteredPositionalPairing;

/// The names a function binds, which of them hold a filtered list, and the value each `let` was set from.
fn lists(view: &View, function: u32) -> (HashSet<String>, HashSet<String>, Vec<(String, String)>) {
    let (mut filtered, mut locals, mut derived) = (HashSet::new(), HashSet::new(), Vec::new());
    for node in view.below(function) {
        match view.kind(node) {
            "let_declaration" => {
                let (Some(pattern), Some(value)) = (view.field(node, "pattern"), view.field(node, "value")) else { continue };
                for name in bound(view, pattern) {
                    let names: Vec<&str> = calls(view, value).into_iter().filter_map(|call| callee(view, call)).collect();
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
        if scope.mismatched(first, second) || given.len() == 1 && chained {
            let message = format!("`{first}` and `{second}` are zipped by position, but one of them was filtered and the other was not, so the pairs no longer line up: pair them before filtering, or filter the pairs.");
            report(view, call, ID, message, out);
        }
    }
}

/// Whether an iterator chain filters on the way: `a.iter().filter(..)`, the chain's own calls only. A chain that
/// does not start an iterator (`option.filter(..)`) is not one.
fn filters_in(view: &View, chain: u32) -> bool {
    let (mut at, mut filters, mut iterates) = (Some(chain), false, false);
    while let Some(call) = at.filter(|node| view.kind(*node) == "call_expression") {
        let name = callee(view, call).unwrap_or_default();
        filters |= FILTERS.contains(&name);
        iterates |= ITERATES.contains(&name);
        at = receiver(view, call);
    }
    filters && iterates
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
            if scope.filtered.contains(*base) || !reported.insert(*node) {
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
