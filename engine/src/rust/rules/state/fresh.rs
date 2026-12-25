//! Entries made only for keys that the map does not hold yet, so adding them replaces nothing.
use crate::rust::rules::support::{
    Origin, View, arguments, callee, calls, declaration, origin, outer_function, receiver,
};
use std::collections::HashSet;

/// Calls that bring entries from another place into a list, so not all of its keys were tested.
const ADDS: &[&str] = &["chain", "extend", "append", "union", "push", "insert"];

/// Calls that make another key of a tested one, which the map can hold already.
const RENAMES: &[&str] = &[
    "to_lowercase",
    "to_uppercase",
    "to_ascii_lowercase",
    "to_ascii_uppercase",
    "trim",
    "trim_start",
    "trim_end",
    "trim_matches",
    "replace",
    "strip_prefix",
    "strip_suffix",
    "split",
    "parent",
    "with_extension",
];

/// Whether a callback changes the key: anywhere in it, or in the first part of the pair it makes.
fn renames(view: &View, call: u32) -> bool {
    let given = arguments(view, call);
    let body = given.first().filter(|given| view.kind(**given) == "closure_expression");
    let Some(mut made) = body.and_then(|callback| view.field(*callback, "body")) else { return false };
    if view.kind(made) == "tuple_expression" {
        made = view.children(made).first().copied().unwrap_or(made);
    }
    calls(view, made).into_iter().any(|inner| callee(view, inner).is_some_and(|name| RENAMES.contains(&name)))
}

/// Whether the call filters its elements by `!target.contains_key(..)`, alone or joined with `&&`.
fn keeps_new(view: &View, call: u32, target: &str) -> bool {
    let given = arguments(view, call);
    let test = given.first().filter(|test| view.kind(**test) == "closure_expression");
    let body = test.and_then(|test| view.field(*test, "body"));
    callee(view, call) == Some("filter") && body.is_some_and(|body| misses(view, body, target))
}

fn misses(view: &View, condition: u32, target: &str) -> bool {
    match view.kind(condition) {
        "binary_expression" if view.marks(condition) == "&&" => {
            view.children(condition).iter().any(|side| misses(view, *side, target))
        }
        "parenthesized_expression" => view.children(condition).first().is_some_and(|only| misses(view, *only, target)),
        "unary_expression" if view.marks(condition) == "!" || view.text(condition).starts_with('!') => {
            view.children(condition).last().is_some_and(|asked| {
                view.kind(*asked) == "call_expression"
                    && callee(view, *asked) == Some("contains_key")
                    && receiver(view, *asked).is_some_and(|on| view.text(on) == target)
            })
        }
        _ => false,
    }
}

/// Whether a list with this name gets entries after it was made.
fn grown(view: &View, function: u32, name: &str) -> bool {
    calls(view, function).into_iter().any(|call| {
        callee(view, call).is_some_and(|called| ADDS.contains(&called))
            && receiver(view, call).is_some_and(|on| view.text(on) == name)
    })
}

/// Whether the entries that a call adds to `target` come from keys that were tested to be new, over as many `let`s and
/// loops as lie between. A name that is filled in another way, a second list
/// that is chained on, or a key changed after the test is not followed. One tested source is enough, since the others are
/// mostly the place that the values are read from.
pub fn fresh_keys(view: &View, call: u32, target: &str) -> bool {
    let Some(function) = outer_function(view, call) else { return false };
    let mut open: Vec<u32> = arguments(view, call);
    if callee(view, call) == Some("insert") {
        open.truncate(1);
    }
    let mut seen = HashSet::new();
    while let Some(source) = open.pop() {
        let made = calls(view, source);
        if made.iter().any(|call| callee(view, *call).is_some_and(|name| ADDS.contains(&name))) {
            return false;
        }
        if made.iter().any(|call| matches!(callee(view, *call), Some("map" | "filter_map" | "flat_map")) && renames(view, *call)) {
            return false;
        }
        if made.iter().any(|call| keeps_new(view, *call, target)) {
            return true;
        }
        for name in view.below(source).filter(|node| view.kind(*node) == "identifier") {
            let Some(holder) = declaration(view, name, view.text(name)).filter(|holder| seen.insert(*holder)) else {
                continue;
            };
            let within = view.below(source).contains(&holder);
            if let Origin::Value(value) = origin(view, name, view.text(name))
                && !within
                && !grown(view, function, view.text(name))
            {
                open.push(value);
            }
        }
    }
    false
}
