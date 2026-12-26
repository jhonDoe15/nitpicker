pub mod deferred;
pub mod exits;
pub mod recorded;
#[cfg(test)]
mod tests;

use crate::rust::rules::crates::resolved;
use crate::rust::rules::per_item::queries::library;
use crate::rust::rules::support::{PER_ELEMENT, View, arguments, bound, callee, declaration, receiver};
use deferred::spawned_here;

const SOURCES: &[&str] = &[
    "iter",
    "iter_mut",
    "into_iter",
    "drain",
    "lines",
    "chars",
    "keys",
    "values",
    "split",
];
const ADAPTERS: &[&str] = &[
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "flatten",
    "enumerate",
    "zip",
    "rev",
    "skip",
    "take",
    "chain",
    "cloned",
    "copied",
    "step_by",
    "peekable",
    "inspect",
    "skip_while",
    "take_while",
    "map_while",
    "scan",
    "buffered",
    "buffer_unordered",
    "into_keys",
    "into_values",
    "trim",
];
const DRAWN: &[&str] = &["iter", "iter_mut", "into_iter", "drain", "keys", "values"];
const BATCHES: &[&str] = &["chunks", "chunks_exact", "chunks_mut", "windows"];
const BATCHED: &[&str] = &["chunk", "batch", "page"];
const ATTEMPTS: &[&str] = &["attempt", "retry", "retries", "tries"];
const CONCURRENT: &[&str] = &["for_each_concurrent", "try_for_each_concurrent", "then", "and_then"];
const OWN_SCOPE: &[&str] = &["sleep", "tick", "delay_for", "begin"];

pub fn stream_iter(view: &View, call: u32) -> bool {
    let function = view.field(call, "function").map_or("", |function| view.text(function));
    let named = |path: &str| path.ends_with("stream::iter") || path == "tokio_stream::iter";
    named(function) || function == "iter" && resolved(view, call).is_some_and(|path| named(&path))
}

pub fn pattern(view: &View, around: u32) -> Option<u32> {
    let condition = view
        .field(around, "condition")
        .filter(|_| view.kind(around) == "while_expression");
    view.field(condition.unwrap_or(around), "pattern")
        .or_else(|| view.field(around, "parameters"))
}

fn pulled(view: &View, around: u32) -> Option<u32> {
    let condition = view
        .field(around, "condition")
        .filter(|at| view.kind(*at) == "let_condition")?;
    let mut at = view.field(condition, "value")?;
    while matches!(view.kind(at), "await_expression" | "try_expression") {
        at = *view.children(at).first()?;
    }
    let pulls = view.kind(at) == "call_expression" && matches!(callee(view, at), Some("next" | "try_next"));
    let on = receiver(view, at).filter(|on| pulls && view.kind(*on) == "identifier")?;
    let held = declaration(view, on, view.text(on)).filter(|held| view.kind(*held) == "let_declaration")?;
    let value = view.field(held, "value")?;
    let drawn = |link: u32| {
        view.kind(link) == "call_expression"
            && (callee(view, link).is_some_and(|name| DRAWN.contains(&name))
                || stream_iter(view, link)
                || rows_as_they_come(view, link))
    };
    chain(view, value).into_iter().any(drawn).then_some(value)
}

fn rows_as_they_come(view: &View, link: u32) -> bool {
    let streams = matches!(
        callee(view, link),
        Some("fetch" | "query_raw" | "load_stream" | "stream")
    );
    streams && library(view, link).is_some()
}

pub fn walked(view: &View, around: u32) -> Option<u32> {
    match view.kind(around) {
        "for_expression" => view.field(around, "value"),
        "while_expression" => pulled(view, around),
        _ => view
            .parent(around)
            .and_then(|list| view.parent(list))
            .and_then(|call| receiver(view, call)),
    }
}

pub fn chain(view: &View, node: u32) -> Vec<u32> {
    let mut found = vec![node];
    let mut at = node;
    loop {
        let next = match view.kind(at) {
            "call_expression" => match receiver(view, at) {
                None if stream_iter(view, at) => arguments(view, at).first().copied(),
                on => on,
            },
            "field_expression" => view.field(at, "value"),
            "await_expression" | "try_expression" | "reference_expression" | "parenthesized_expression" => {
                view.children(at).last().copied()
            }
            _ => None,
        };
        let Some(next) = next else { return found };
        found.push(next);
        at = next;
    }
}

fn calls_any(view: &View, node: u32, names: &[&str]) -> bool {
    view.below(node)
        .filter(|inner| view.kind(*inner) == "call_expression")
        .any(|inner| callee(view, inner).is_some_and(|name| names.contains(&name)))
}

fn constant(name: &str) -> bool {
    let last = name.rsplit("::").next().unwrap_or(name);
    last.len() > 1
        && last
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn written_out(view: &View, value: u32) -> bool {
    view.kind(value) == "array_expression"
        || view.kind(value) == "macro_invocation" && view.text(value).starts_with("vec![")
}

fn number(view: &View, node: u32) -> bool {
    view.kind(node) == "integer_literal" || constant(view.text(node))
}

fn bounded(view: &View, range: u32) -> bool {
    !view.text(range).trim_end().ends_with("..")
}

fn capped(view: &View, link: u32) -> bool {
    if view.kind(link) == "call_expression" {
        let taken = callee(view, link) == Some("take");
        return taken && arguments(view, link).first().is_some_and(|most| number(view, *most));
    }
    let held = declaration(view, link, view.text(link)).filter(|_| view.kind(link) == "identifier");
    let kind = held.and_then(|held| view.field(held, "type"));
    kind.is_some_and(|kind| view.kind(kind) == "array_type" || view.text(kind).contains("ArrayVec<"))
}

pub fn few(view: &View, iterable: u32) -> bool {
    let counted =
        |link: u32| view.kind(link) == "range_expression" && bounded(view, link) && !view.text(link).contains(".len()");
    chain(view, iterable)
        .into_iter()
        .any(|link| capped(view, link) || counted(link))
}

pub fn fixed(view: &View, iterable: u32) -> bool {
    let links = chain(view, iterable);
    let text = view.text(iterable).to_ascii_lowercase();
    if calls_any(view, iterable, BATCHES) || BATCHED.iter().any(|word| text.contains(word)) {
        return true;
    }
    let Some(&source) = links.last() else { return false };
    match view.kind(source) {
        "range_expression" => bounded(view, source) && view.children(source).iter().all(|limit| number(view, *limit)),
        "identifier" | "scoped_identifier" => {
            constant(view.text(source))
                || declaration(view, source, view.text(source))
                    .filter(|held| view.kind(*held) == "let_declaration")
                    .and_then(|held| view.field(held, "value"))
                    .is_some_and(|value| chain(view, value).last().is_some_and(|base| written_out(view, *base)))
        }
        _ => written_out(view, source),
    }
}

fn retries(view: &View, around: u32, iterable: u32) -> bool {
    let range = chain(view, iterable)
        .iter()
        .any(|link| view.kind(*link) == "range_expression");
    let binding = view.field(around, "pattern").map_or("", |pattern| view.text(pattern));
    range && (binding == "_" || ATTEMPTS.iter().any(|word| binding.contains(word)))
}

fn streamed(view: &View, on: u32) -> bool {
    for link in chain(view, on) {
        if view.kind(link) != "call_expression" {
            continue;
        }
        let name = callee(view, link).unwrap_or_default();
        if SOURCES.contains(&name) || stream_iter(view, link) || rows_as_they_come(view, link) {
            return true;
        }
        if !ADAPTERS.contains(&name) {
            return false;
        }
    }
    false
}

pub fn per_element(view: &View, call: u32, passed: u32) -> bool {
    let Some(name) = callee(view, call) else { return false };
    let Some(on) = receiver(view, call) else { return false };
    let concurrent = CONCURRENT.contains(&name) && arguments(view, call).contains(&passed);
    (PER_ELEMENT.contains(&name) || concurrent) && streamed(view, on) && !fixed(view, on)
}

fn closure_runs_per_element(view: &View, closure: u32) -> bool {
    view.parent(closure)
        .filter(|list| view.kind(*list) == "arguments")
        .and_then(|list| view.parent(list))
        .is_some_and(|call| per_element(view, call, closure))
}

pub fn per_item(view: &View, node: u32) -> Option<u32> {
    let mut at = node;
    while let Some(outer) = view.parent(at) {
        if spawned_here(view, at) {
            return None;
        }
        match view.kind(outer) {
            "function_item" => return None,
            "while_expression" if view.nodes[at as usize].field == Some("body") => {
                let drawn = walked(view, outer).filter(|drawn| !fixed(view, *drawn) && !few(view, *drawn));
                return drawn.filter(|_| !calls_any(view, at, OWN_SCOPE)).map(|_| outer);
            }
            "while_expression" | "loop_expression" => return None,
            "for_expression" if view.nodes[at as usize].field == Some("body") => {
                let iterable = view.field(outer, "value")?;
                let skipped = fixed(view, iterable) || few(view, iterable) || retries(view, outer, iterable);
                return (!skipped && !calls_any(view, at, OWN_SCOPE)).then_some(outer);
            }
            "closure_expression" if closure_runs_per_element(view, outer) => {
                let walks = view.parent(outer).and_then(|list| view.parent(list));
                let skipped = walks
                    .and_then(|call| receiver(view, call))
                    .is_some_and(|walked| few(view, walked));
                return (!skipped && !calls_any(view, outer, OWN_SCOPE)).then_some(outer);
            }
            _ => {}
        }
        at = outer;
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Loop,
    Closure,
}

pub fn repeated(view: &View, node: u32) -> Option<Repeat> {
    let mut at = node;
    let mut found = None;
    while let Some(outer) = view.parent(at) {
        let body = view.nodes[at as usize].field == Some("body");
        match view.kind(outer) {
            "function_item" => break,
            "while_expression" | "loop_expression" => return Some(Repeat::Loop),
            "for_expression" if body && view.field(outer, "value").is_some_and(|over| !fixed(view, over)) => {
                return Some(Repeat::Loop);
            }
            "closure_expression" if closure_runs_per_element(view, outer) => found = Some(Repeat::Closure),
            _ => {}
        }
        at = outer;
    }
    found
}

pub fn loop_bound(view: &View, around: u32, name: &str) -> bool {
    pattern(view, around).is_some_and(|pattern| bound(view, pattern).iter().any(|found| found == name))
}

pub fn within(view: &View, outer: u32, inner: u32) -> bool {
    let (outer, inner) = (&view.nodes[outer as usize], &view.nodes[inner as usize]);
    outer.start <= inner.start && inner.end <= outer.end
}
