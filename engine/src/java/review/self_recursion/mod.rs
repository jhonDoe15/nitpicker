//! `SelfRecursion`: a method that calls itself, or methods of one file that call each other, without a count that
//! stops them.
mod bounded;
mod calls;
mod graph;
mod overloads;
mod receivers;

use super::source::Source;
use super::{Row, row};
use calls::Call;
use serde_json::json;
use std::collections::HashSet;

struct Recursion<'c> {
    call: &'c Call,
    mutual: bool,
}

fn branches(text: &str) -> bool {
    matches!(
        text,
        "if" | "else"
            | "switch"
            | "when"
            | "for"
            | "while"
            | "do"
            | "try"
            | "catch"
            | "throw"
            | "?"
            | "?:"
            | "&&"
            | "||"
    )
}

/// Whether a call closes a cycle and its method is the first of that cycle in the file.
fn starts_cycle(source: &Source, call: &Call, calls: &[Call]) -> bool {
    if !graph::reachable(call.target, calls).contains(&call.source) {
        return false;
    }
    let first = source.frames[call.source].open;
    graph::reachable(call.source, calls)
        .into_iter()
        .filter(|member| graph::reachable(*member, calls).contains(&call.source))
        .all(|member| first <= source.frames[member].open)
}

fn recursions<'c>(source: &Source, calls: &'c [Call]) -> Vec<Recursion<'c>> {
    let mut reported = HashSet::new();
    let mut found = Vec::new();
    for call in calls {
        let key = (call.source, call.target);
        let mutual = call.source != call.target;
        if reported.contains(&key) || (mutual && !starts_cycle(source, call, calls)) {
            continue;
        }
        reported.insert(key);
        let endless = !mutual && call.plain && !source.has_text(source.frames[call.source].body, branches);
        if !endless {
            found.push(Recursion { call, mutual });
        }
    }
    found
}

pub fn rows(display: &str, source: &Source) -> Vec<Row> {
    let calls = bounded::without_bounded(source, calls::find(source));
    recursions(source, &calls)
        .into_iter()
        .map(|Recursion { call, mutual }| {
            let (name, other) = (source.frames[call.source].name, source.frames[call.target].name);
            row(
                display,
                source.line(call.index),
                json!({ "name": name, "other": other, "mutual": mutual }),
            )
        })
        .collect()
}
