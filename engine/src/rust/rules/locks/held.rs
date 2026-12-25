use super::methods::{Call, Held, called, enclosing, switched_off};
use super::takes::{Take, taken_by};
use crate::rust::bindings::{Binding, Bindings};
use crate::rust::rules::per_item::graph;
use crate::rust::rules::support::{View, callee, in_test};
use std::ops::Range;

const BORROWS: &[&str] = &[
    "field_expression",
    "reference_expression",
    "unary_expression",
    "index_expression",
    "binary_expression",
];

const READS: &[&str] = &[
    "format",
    "print",
    "println",
    "eprint",
    "eprintln",
    "write",
    "writeln",
    "panic",
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "log",
];

const GIVES_UP: &[&str] = &["downgrade", "unlock"];

const OPENS: &[&str] = &["Ok(", "Some("];

pub fn of(view: &View, bindings: &Bindings) -> Vec<Held> {
    let guards = bindings
        .all()
        .iter()
        .filter_map(|binding| guard(view, binding).map(|take| (binding, take)));
    guards
        .filter_map(|(binding, take)| held(view, bindings, binding, take))
        .collect()
}

pub fn is_guard(view: &View, binding: &Binding) -> bool {
    guard(view, binding).is_some()
}

fn guard(view: &View, binding: &Binding) -> Option<Take> {
    if !matches!(view.kind(binding.holder), "let_declaration" | "let_condition") {
        return None;
    }
    let written = view.text(view.field(binding.holder, "pattern")?);
    let opened = OPENS
        .iter()
        .find_map(|open| written.strip_prefix(open)?.strip_suffix(')'));
    let name = opened.unwrap_or(written).trim();
    if name.strip_prefix("mut ").unwrap_or(name).trim() != binding.name {
        return None;
    }
    taken_by(view, view.field(binding.holder, "value")?, opened.is_some())
}

fn held(view: &View, bindings: &Bindings, binding: &Binding, take: Take) -> Option<Held> {
    if in_test(view, binding.holder) || switched_off(view, binding.holder) {
        return None;
    }
    let body = bindings.body(binding.holder)?.node;
    let live = live(view, bindings, binding, body);
    let method = enclosing(view, binding.holder)?;
    let id = graph::declared(view, method)?;
    let holder = id.rsplit_once("::")?.0.to_string();
    let (mut takes, mut calls) = (Vec::new(), Vec::new());
    for node in view.below(body).filter(|node| view.kind(*node) == "call_expression") {
        let span = &view.nodes[node as usize];
        let inside = live.start <= span.start && span.end <= live.end;
        if !inside || bindings.body(node).is_none_or(|around| around.node != body) || switched_off(view, node) {
            continue;
        }
        takes.extend(Take::of(view, node));
        calls.extend(called(view, node).map(|(target, name)| Call::of(view, node, target, name)));
    }
    Some(Held {
        holder,
        method: id,
        live,
        take,
        takes,
        calls,
    })
}

pub fn live(view: &View, bindings: &Bindings, binding: &Binding, body: u32) -> Range<usize> {
    let reads = view.below(body).filter(|node| {
        view.kind(*node) == "identifier" && bindings.resolve(*node).is_some_and(|read| read.node == binding.node)
    });
    let ends = reads
        .filter(|read| !keeps(view, *read, body))
        .map(|read| view.nodes[read as usize].start);
    binding.scope.start..ends.min().unwrap_or(binding.scope.end)
}

fn keeps(view: &View, read: u32, body: u32) -> bool {
    let Some(parent) = view.parent(read) else { return false };
    let borrowed = BORROWS.contains(&view.kind(parent)) || in_macro(view, parent);
    borrowed && !gives_up(view, parent) && !moved_into_a_closure(view, read, body)
}

fn in_macro(view: &View, parent: u32) -> bool {
    let call = view.parent(parent).filter(|_| view.kind(parent) == "token_tree");
    let name = call
        .and_then(|call| view.field(call, "macro"))
        .map(|name| view.text(name))
        .unwrap_or_default();
    READS.contains(&name.rsplit("::").next().unwrap_or_default())
}

fn gives_up(view: &View, field: u32) -> bool {
    view.parent(field)
        .filter(|call| view.field(*call, "function") == Some(field))
        .and_then(|call| callee(view, call))
        .is_some_and(|name| GIVES_UP.contains(&name))
}

fn moved_into_a_closure(view: &View, read: u32, body: u32) -> bool {
    let mut at = view.parent(read);
    while let Some(outer) = at.filter(|outer| *outer != body) {
        let takes = matches!(view.kind(outer), "closure_expression" | "async_block");
        if takes && view.marks(outer).split(' ').any(|mark| mark == "move") {
            return true;
        }
        at = view.parent(outer);
    }
    false
}
