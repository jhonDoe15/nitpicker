//! `no-filtered-positional-pairing` (#2129): a list that was filtered, paired by position with one that was not:
//! zipped, indexed with one index, or indexed with a position found in the other.
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, named_children, walk};
use crate::rust::rules::support::{Origin, arguments, origin, bound, callee, calls, collection, in_test, receiver, report};
use std::collections::HashSet;
use tree_sitter::Node;

pub const ID: &str = "no-filtered-positional-pairing";
const FILTERS: &[&str] = &["filter", "filter_map", "skip_while", "take_while", "dedup", "dedup_by_key"];
const ITERATES: &[&str] = &["iter", "iter_mut", "into_iter", "drain", "chars", "lines", "keys", "values"];
const DROPS: &[&str] = &["retain", "retain_mut", "dedup", "dedup_by_key", "dedup_by", "remove", "swap_remove", "truncate"];

pub struct FilteredPositionalPairing;

/// The names a function binds, which of them hold a filtered list, and the value each `let` was set from.
fn lists(file: &SourceFile, function: Node) -> (HashSet<String>, HashSet<String>, Vec<(String, String)>) {
    let (mut filtered, mut locals, mut derived) = (HashSet::new(), HashSet::new(), Vec::new());
    walk(function, |node| {
        match node.kind() {
            "let_declaration" => {
                let (Some(pattern), Some(value)) = (node.child_by_field_name("pattern"), node.child_by_field_name("value")) else { return };
                for name in bound(file, pattern) {
                    let names: Vec<&str> = calls(value).into_iter().filter_map(|call| callee(file, call)).collect();
                    if names.contains(&"collect") && names.iter().any(|name| FILTERS.contains(name)) {
                        filtered.insert(name.clone());
                    }
                    derived.push((name.clone(), file.text_of(value).to_string()));
                    locals.insert(name);
                }
            }
            "parameter" => {
                if let Some(pattern) = node.child_by_field_name("pattern") {
                    locals.extend(bound(file, pattern));
                }
            }
            "call_expression" if callee(file, node).is_some_and(|name| DROPS.contains(&name)) => {
                if let Some(on) = receiver(node).filter(|on| on.kind() == "identifier") {
                    filtered.insert(file.text_of(on).to_string());
                }
            }
            _ => {}
        }
    });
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

fn zips(file: &SourceFile, scope: &Scope, function: Node, out: &mut Vec<Finding>) {
    for call in calls(function).into_iter().filter(|call| callee(file, *call) == Some("zip")) {
        let given = arguments(call);
        let (first, second) = match (receiver(call), given.as_slice()) {
            (Some(on), [other]) => (collection(file, on), collection(file, *other)),
            (None, [a, b]) => (collection(file, *a), collection(file, *b)),
            _ => continue,
        };
        let chained = receiver(call).is_some_and(|on| filters_in(file, on)) != given.first().is_some_and(|other| filters_in(file, *other));
        if scope.mismatched(first, second) || given.len() == 1 && chained {
            let message = format!("`{first}` and `{second}` are zipped by position, but one of them was filtered and the other was not, so the pairs no longer line up: pair them before filtering, or filter the pairs.");
            report(file, call, ID, message, out);
        }
    }
}

/// Whether an iterator chain filters on the way: `a.iter().filter(..)`, the chain's own calls only. A chain that
/// does not start an iterator (`option.filter(..)`) is not one.
fn filters_in(file: &SourceFile, chain: Node) -> bool {
    let (mut at, mut filters, mut iterates) = (Some(chain), false, false);
    while let Some(call) = at.filter(|node| node.kind() == "call_expression") {
        let name = callee(file, call).unwrap_or_default();
        filters |= FILTERS.contains(&name);
        iterates |= ITERATES.contains(&name);
        at = receiver(call);
    }
    filters && iterates
}

/// The base name of `a[i]`, with the index text, when the base is a plain name.
fn indexed<'f>(file: &'f SourceFile, node: Node) -> Option<(&'f str, &'f str)> {
    let parts = named_children(node);
    let (base, index) = (parts.first()?, parts.get(1)?);
    (base.kind() == "identifier" && index.kind() == "identifier").then(|| (file.text_of(*base), file.text_of(*index)))
}

/// The list a position was found in, when the index was set from `list.iter().position(..)` or bound by a loop over
/// `list.iter().enumerate()`.
fn found_in<'f>(file: &'f SourceFile, used: Node, index: &str) -> Option<&'f str> {
    let Origin::Value(value) = origin(file, used, index) else { return None };
    let found = calls(value).into_iter().find(|call| matches!(callee(file, *call), Some("position" | "rposition" | "enumerate")))?;
    receiver(found).map(|on| collection(file, on))
}

fn indexes(file: &SourceFile, scope: &Scope, function: Node, out: &mut Vec<Finding>) {
    let mut seen: Vec<(&str, &str, Node)> = Vec::new();
    walk(function, |node| {
        if node.kind() == "index_expression" {
            if let Some((base, index)) = indexed(file, node) {
                seen.push((base, index, node));
            }
        }
    });
    let mut reported = HashSet::new();
    for (base, index, node) in &seen {
        let partner = seen.iter().find(|(other, same, _)| same == index && scope.mismatched(base, other)).map(|(other, _, _)| *other);
        if let Some(other) = partner.or_else(|| found_in(file, *node, index).filter(|other| scope.mismatched(base, other))) {
            if scope.filtered.contains(*base) || !reported.insert(node.id()) {
                continue;
            }
            let message = format!("`{base}[{index}]` reads a position of `{other}`, but `{other}` was filtered and `{base}` was not, so the positions no longer line up: pair them before filtering.");
            report(file, *node, ID, message, out);
        }
    }
}

impl crate::engine::FileRule for FilteredPositionalPairing {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let mut functions = Vec::new();
        walk(file.tree.root_node(), |node| {
            if node.kind() == "function_item" && !in_test(file, node) {
                functions.push(node);
            }
        });
        for function in functions {
            let (filtered, locals, derived) = lists(file, function);
            let scope = Scope { filtered, locals, derived };
            zips(file, &scope, function, out);
            if !scope.filtered.is_empty() {
                indexes(file, &scope, function, out);
            }
        }
    }
}
