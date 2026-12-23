pub mod graph;
pub mod io;
pub mod queries;
pub mod regex;
#[cfg(test)]
mod tests;

use crate::engine::source::SourceFile;
use crate::rust::rules::support::{PER_ELEMENT, View, arguments, callee, in_test, receiver};

const SOURCES: &[&str] = &["iter", "iter_mut", "into_iter", "drain", "lines", "chars", "keys", "values", "split"];
const BATCHES: &[&str] = &["chunks", "chunks_exact", "chunks_mut", "windows"];
const CONCURRENT: &[&str] = &["for_each_concurrent", "try_for_each_concurrent", "then", "and_then"];
const OWN_SCOPE: &[&str] = &["sleep", "tick", "delay_for", "begin"];

pub fn skipped_file(file: &SourceFile) -> bool {
    let path = file.path.replace('\\', "/");
    ["tests/", "benches/", "examples/"]
        .iter()
        .any(|folder| path.starts_with(folder) || path.contains(&format!("/{folder}")))
}

pub fn production(view: &View, node: u32) -> bool {
    !skipped_file(view.file) && !in_test(view, node)
}

pub fn chain(view: &View, node: u32) -> Vec<u32> {
    let mut found = vec![node];
    let mut at = node;
    loop {
        let next = match view.kind(at) {
            "call_expression" => receiver(view, at),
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
    last.len() > 1 && last.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn detached(view: &View, node: u32) -> bool {
    view.parent(node).filter(|list| view.kind(*list) == "arguments").and_then(|list| view.parent(list)).is_some_and(
        |call| callee(view, call).is_some_and(|name| name.starts_with("spawn")),
    )
}

fn fixed(view: &View, iterable: u32) -> bool {
    let links = chain(view, iterable);
    if calls_any(view, iterable, BATCHES) {
        return true;
    }
    let Some(&source) = links.last() else { return false };
    match view.kind(source) {
        "array_expression" => true,
        "range_expression" => view.children(source).iter().all(|bound| {
            view.kind(*bound) == "integer_literal" || constant(view.text(*bound))
        }),
        "identifier" | "scoped_identifier" => constant(view.text(source)),
        _ => false,
    }
}

fn per_element_closure(view: &View, closure: u32) -> bool {
    let Some(list) = view.parent(closure).filter(|list| view.kind(*list) == "arguments") else { return false };
    let Some(call) = view.parent(list) else { return false };
    let Some(name) = callee(view, call) else { return false };
    let Some(on) = receiver(view, call) else { return false };
    let streamed = chain(view, on).iter().any(|link| {
        view.kind(*link) == "call_expression"
            && (callee(view, *link).is_some_and(|source| SOURCES.contains(&source))
                || view.field(*link, "function").is_some_and(|f| view.text(f).ends_with("stream::iter")))
    });
    let concurrent = CONCURRENT.contains(&name) && arguments(view, call).contains(&closure);
    (PER_ELEMENT.contains(&name) || concurrent) && streamed && !fixed(view, on)
}

pub fn per_item(view: &View, node: u32) -> Option<u32> {
    let mut at = node;
    while let Some(outer) = view.parent(at) {
        if detached(view, at) {
            return None;
        }
        match view.kind(outer) {
            "function_item" => return None,
            "while_expression" | "loop_expression" => return None,
            "for_expression" if view.nodes[at as usize].field == Some("body") => {
                let iterable = view.field(outer, "value")?;
                return (!fixed(view, iterable) && !calls_any(view, at, OWN_SCOPE)).then_some(outer);
            }
            "closure_expression" if per_element_closure(view, outer) => {
                return (!calls_any(view, outer, OWN_SCOPE)).then_some(outer);
            }
            _ => {}
        }
        at = outer;
    }
    None
}
