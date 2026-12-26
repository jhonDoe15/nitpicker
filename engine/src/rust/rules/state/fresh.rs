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

/// Calls that hand on the same key.
const SAME: &[&str] = &["clone", "to_string", "to_owned", "into", "as_str", "as_ref", "to_vec"];
const TURNS: &[&str] = &["map", "filter_map", "flat_map"];

fn callback(view: &View, call: u32) -> Option<(u32, u32)> {
    let closure = arguments(view, call)
        .first()
        .copied()
        .filter(|given| view.kind(*given) == "closure_expression")?;
    let mut body = view.field(closure, "body")?;
    loop {
        body = match view.kind(body) {
            "block" => view.children(body).last().copied()?,
            "call_expression" if callee(view, body) == Some("Some") => arguments(view, body).first().copied()?,
            _ => return Some((closure, body)),
        };
    }
}

/// Which part of an element a callback reads as its key: nothing for the whole element, `0` for the first part of a
/// pair, or the name of a field. A key that is made from the element is no part of it.
fn part<'f>(view: &View<'f>, closure: u32, key: u32) -> Option<&'f str> {
    let mut at = key;
    loop {
        at = match view.kind(at) {
            "reference_expression" | "unary_expression" | "parenthesized_expression" => {
                view.children(at).last().copied()?
            }
            "call_expression" if callee(view, at).is_some_and(|name| SAME.contains(&name)) => receiver(view, at)?,
            "field_expression" if part(view, closure, view.field(at, "value")?) == Some("") => {
                return view.field(at, "field").map(|field| view.text(field));
            }
            "identifier" => break,
            _ => return None,
        };
    }
    let mut pattern = view.children(view.field(closure, "parameters")?).first().copied()?;
    while view.kind(pattern) == "reference_pattern" {
        pattern = view.children(pattern).last().copied()?;
    }
    if view.kind(pattern) != "tuple_pattern" {
        return (view.text(pattern) == view.text(at)).then_some("");
    }
    let first = view
        .children(pattern)
        .first()
        .map(|first| view.text(*first).trim_start_matches(['&', ' ']));
    (first == Some(view.text(at))).then_some("0")
}

/// Whether a callback hands on the tested part of the element as the key of the entry it makes. A callback that makes
/// no pair is only seen to change the key when it calls one of `RENAMES`.
fn keeps_key(view: &View, call: u32, tested: &[&str]) -> bool {
    let Some((closure, made)) = callback(view, call) else {
        return true;
    };
    if view.kind(made) == "tuple_expression" {
        let key = view.children(made).first().and_then(|key| part(view, closure, *key));
        return key.is_some_and(|key| tested.contains(&key));
    }
    !calls(view, made)
        .into_iter()
        .any(|inner| callee(view, inner).is_some_and(|name| RENAMES.contains(&name)))
}

/// Whether the elements that a call walks come from a map or a set, which holds each key once.
fn walks_map(view: &View, call: u32) -> bool {
    let mut at = call;
    while let Some(inner) = receiver(view, at) {
        at = inner;
    }
    let holder = declaration(view, at, view.text(at)).filter(|_| view.kind(at) == "identifier");
    let written = holder
        .into_iter()
        .flat_map(|holder| [view.field(holder, "type"), view.field(holder, "value")]);
    written
        .flatten()
        .any(|written| ["Map", "Set"].iter().any(|kind| view.text(written).contains(kind)))
}

/// Whether the call keeps only elements whose key passed `!target.contains_key(..)`, and all that is chained on it hands
/// on that key. Two entries of a list of pairs can hold one key, so pairs count only when they come from a map.
fn keeps_new(view: &View, call: u32, target: &str) -> bool {
    let test = callback(view, call).filter(|_| callee(view, call) == Some("filter"));
    let Some(key) =
        test.and_then(|(closure, body)| missed(view, body, target).and_then(|key| part(view, closure, key)))
    else {
        return false;
    };
    if !(key.is_empty() || key == "0" && walks_map(view, call)) {
        return false;
    }
    let mut tested = key;
    let mut at = call;
    while let Some(next) = view
        .parent(at)
        .filter(|field| view.kind(*field) == "field_expression")
        .and_then(|field| view.parent(field))
    {
        if callee(view, next).is_some_and(|name| TURNS.contains(&name)) {
            if !keeps_key(view, next, &[tested]) {
                return false;
            }
            tested = if callback(view, next).is_some_and(|(_, made)| view.kind(made) == "tuple_expression") {
                "0"
            } else {
                ""
            };
        }
        at = next;
    }
    true
}

/// The key that a condition says `target` does not hold.
fn missed(view: &View, condition: u32, target: &str) -> Option<u32> {
    match view.kind(condition) {
        "binary_expression" if view.marks(condition) == "&&" => view
            .children(condition)
            .iter()
            .find_map(|side| missed(view, *side, target)),
        "parenthesized_expression" => view
            .children(condition)
            .first()
            .and_then(|only| missed(view, *only, target)),
        "unary_expression" if view.text(condition).starts_with('!') => {
            let asked = view
                .children(condition)
                .last()
                .copied()
                .filter(|asked| view.kind(*asked) == "call_expression")?;
            let on = receiver(view, asked).filter(|_| callee(view, asked) == Some("contains_key"))?;
            (view.text(on) == target)
                .then(|| arguments(view, asked).first().copied())
                .flatten()
        }
        _ => None,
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
/// that is chained on, or a key changed after the test is not followed. One tested source is enough, since the others
/// are mostly the place that the values are read from.
pub fn fresh_keys(view: &View, call: u32, target: &str) -> bool {
    let Some(function) = outer_function(view, call) else {
        return false;
    };
    let mut open: Vec<u32> = arguments(view, call);
    if callee(view, call) == Some("insert") {
        open.truncate(1);
    }
    let mut seen = HashSet::new();
    while let Some(source) = open.pop() {
        let made = calls(view, source);
        if made
            .iter()
            .any(|call| callee(view, *call).is_some_and(|name| ADDS.contains(&name)))
        {
            return false;
        }
        if made.iter().any(|call| keeps_new(view, *call, target)) {
            return true;
        }
        let turns = |call: &&u32| callee(view, **call).is_some_and(|name| TURNS.contains(&name));
        if !made.iter().filter(turns).all(|call| keeps_key(view, *call, &["", "0"])) {
            return false;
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
