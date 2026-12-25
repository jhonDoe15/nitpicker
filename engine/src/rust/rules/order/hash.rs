//! `no-hash-order-output` (#4983): the items of a default-hasher `HashMap` or `HashSet` end up, in the order the
//! hasher gave them, in a `String` that leaves the function, or are joined, written or compared. The hasher is
//! seeded per process, so two runs of the same program give different output. clippy's `iter_over_hash_type` is a
//! restriction lint that reports every loop, whether the order is seen or not.
use super::fate;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::{Bindings, Hint, Typer};
use crate::rust::rules::support::{View, callee, receiver, report};

/// The rule id, as `rust-rules/<id>` names it.
pub const ID: &str = "no-hash-order-output";

/// Methods that walk a hash collection in the hasher's order.
const WALKS: &[&str] = &[
    "iter",
    "iter_mut",
    "keys",
    "values",
    "values_mut",
    "into_iter",
    "into_keys",
    "into_values",
    "drain",
];

/// Reports hash-ordered items reaching ordered output.
pub struct HashOrderOutput;

/// Whether the type is the standard library's hash map or set with the default, per-process hasher.
fn seeded(text: &str) -> bool {
    let bare = text.trim_start_matches('&').trim_start_matches("mut ");
    let (path, generics) = bare.split_once('<').unwrap_or((bare, ""));
    let allowed = match path {
        "std::collections::HashMap" => 2,
        "std::collections::HashSet" => 1,
        _ => return false,
    };
    let mut depth = 0;
    let commas = generics.chars().filter(|c| {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            _ => {}
        }
        *c == ',' && depth == 0
    });
    commas.count() < allowed
}

struct Facts<'a, 'f> {
    typer: Typer<'a, 'f>,
    bindings: std::rc::Rc<Bindings>,
}

impl Facts<'_, '_> {
    fn hashed(&self, node: u32) -> bool {
        let known = |read: u32| {
            self.bindings
                .resolve(read)
                .map_or(Hint::Unknown, |binding| binding.hint.clone())
        };
        matches!(self.typer.value(node, &known), Hint::Written(text) if seeded(&text))
    }
}

/// The expression a `for` loop walks in hash order: `&map`, `map`, or a walking call on one.
fn walked(view: &View, facts: &Facts, value: u32) -> bool {
    let mut at = value;
    if view.kind(at) == "reference_expression" {
        let Some(inner) = view.field(at, "value") else {
            return false;
        };
        at = inner;
    }
    if view.kind(at) == "call_expression" && callee(view, at).is_some_and(|name| WALKS.contains(&name)) {
        return receiver(view, at).is_some_and(|on| facts.hashed(on));
    }
    facts.hashed(at)
}

impl crate::engine::FileRule for HashOrderOutput {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let facts = Facts {
            typer: Typer::new(&view),
            bindings: view.bindings(),
        };
        for node in view.all() {
            let found = match view.kind(node) {
                "call_expression" if callee(&view, node).is_some_and(|name| WALKS.contains(&name)) => {
                    receiver(&view, node)
                        .filter(|on| facts.hashed(*on))
                        .and_then(|on| fate::of_chain(&view, node).map(|sink| (on, sink)))
                }
                "for_expression" => view
                    .field(node, "value")
                    .filter(|value| walked(&view, &facts, *value))
                    .and_then(|value| fate::of_loop(&view, node).map(|sink| (value, sink))),
                _ => None,
            };
            if let Some((source, sink)) = found {
                let message = format!(
                    "`{}` is walked in hash order, which differs on every run, and the items {sink}: \
                     sort them, or keep them in a `BTreeMap` or `BTreeSet`.",
                    view.text(source)
                );
                report(&view, node, ID, message, out);
            }
        }
    }
}
