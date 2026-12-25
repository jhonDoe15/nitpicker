//! `no-vec-front-shift-in-loop` (#3995): `v.remove(0)` or `v.insert(0, x)` inside a loop, on a vector declared
//! outside it: a work list drained from the front, or leading items stripped or prepended one at a time. Each call
//! shifts every element, so n passes cost O(n^2). clippy's `manual_while_let_some` only covers `pop()`.
use super::passes::leaving::{goes_on, repeating_loop};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{
    Origin, View, arguments, bound_within, callee, declaration, in_test, origin, receiver, report,
};

/// The rule id, as `rust-rules/<id>` names it.
pub const ID: &str = "no-vec-front-shift-in-loop";
/// Declared types whose front is cheap to change (`VecDeque`), whose length is small and fixed, or whose `insert`
/// takes a key, not a position.
const SKIPPED: &[&str] = &[
    "VecDeque",
    "SmallVec",
    "smallvec!",
    "ArrayVec",
    "TinyVec",
    "HashMap",
    "BTreeMap",
    "IndexMap",
    "HashSet",
    "BTreeSet",
    "IndexSet",
];

/// Reports `remove(0)` and `insert(0, _)` on a vector that outlives the loop calling it.
pub struct VecFrontShift;

/// Whether a call removes or inserts at position 0: `remove(0)` or `insert(0, x)`.
fn front_shift(view: &View, call: u32) -> bool {
    let given = arguments(view, call);
    let at_front = given
        .first()
        .is_some_and(|first| view.kind(*first) == "integer_literal" && view.text(*first) == "0");
    at_front
        && matches!(
            (callee(view, call), given.len()),
            (Some("remove"), 1) | (Some("insert"), 2)
        )
}

/// The variable a receiver hangs off: `v` of `v` or `v.items.list`, `self` of `self.queue`. A receiver read from an
/// index or a call has none, since each pass may reach a different vector.
fn root(view: &View, receiver: u32) -> Option<u32> {
    let mut at = receiver;
    while let Some(inner) = view.field(at, "value").filter(|_| view.kind(at) == "field_expression") {
        at = inner;
    }
    matches!(view.kind(at), "identifier" | "self").then_some(at)
}

/// Whether the variable is declared with a type in `SKIPPED`, written on its `let` or parameter, or made by its value.
fn skipped_type(view: &View, variable: u32) -> bool {
    let written = |holder: u32| {
        ["type", "value"]
            .into_iter()
            .filter_map(|field| view.field(holder, field))
            .map(|part| view.text(part))
            .collect::<Vec<_>>()
    };
    declaration(view, variable, view.text(variable)).is_some_and(|holder| {
        written(holder)
            .iter()
            .any(|text| SKIPPED.iter().any(|name| text.contains(name)))
    })
}

/// Whether the pass gives the variable another value that is not made from it, or the element that the call took out of
/// a list that hangs off it: the next pass then shifts another list. Only an assignment that every pass runs counts.
fn moves_on(view: &View, pass: u32, call: u32, on: u32, variable: u32) -> bool {
    let name = view.text(variable);
    let names_it = |source: u32| {
        view.below(source)
            .any(|node| matches!(view.kind(node), "identifier" | "self") && view.text(node) == name)
    };
    let is_other = |right: u32| {
        let taken = on != variable && view.below(right).contains(&call);
        let source = made_from(view, pass, right);
        taken || !names_it(source) || (on != variable && source == call)
    };
    let body = view.field(pass, "body");
    let statements = body.map(|body| view.children(body)).unwrap_or_default();
    let shift = statements
        .iter()
        .position(|statement| view.below(*statement).contains(&call))
        .unwrap_or_default();
    let skipped = |at: usize| at > shift && statements[shift..at].iter().any(|statement| goes_on(view, *statement));
    let firsts = statements.iter().enumerate().filter(|(at, _)| !skipped(*at));
    firsts
        .filter_map(|(_, statement)| view.children(*statement).first())
        .any(|set| {
            view.kind(*set) == "assignment_expression"
                && view.field(*set, "left").is_some_and(|left| view.text(left) == name)
                && view.field(*set, "right").is_some_and(is_other)
        })
}

/// The value behind a name, over the names that the pass binds to one another.
fn made_from(view: &View, pass: u32, right: u32) -> u32 {
    let mut source = right;
    while let Some(value) =
        value_in(view, pass, source).filter(|value| view.kind(source) == "identifier" && *value < source)
    {
        source = value;
    }
    source
}

/// The value that a name was bound to inside the pass.
fn value_in(view: &View, pass: u32, name: u32) -> Option<u32> {
    match origin(view, name, view.text(name)) {
        Origin::Value(value) if view.below(pass).contains(&value) => Some(value),
        _ => None,
    }
}

fn check_call(view: &View, call: u32, out: &mut Vec<Finding>) {
    let Some(on) = receiver(view, call) else { return };
    let Some(variable) = root(view, on) else { return };
    let Some(pass) = repeating_loop(view, call) else { return };
    let fresh = view.kind(variable) == "identifier" && bound_within(view, pass, variable, view.text(variable));
    if fresh || moves_on(view, pass, call, on, variable) || on == variable && skipped_type(view, variable) {
        return;
    }
    let message = format!(
        "`{}` runs on every pass of the loop and shifts every element of `{}`, so the loop is quadratic: use a `VecDeque` (`pop_front`, `push_front`), or `drain(..k)` once after the loop, or push and `reverse()` once.",
        view.text(call),
        view.text(on)
    );
    report(view, call, ID, message, out);
}

impl crate::engine::FileRule for VecFrontShift {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        for call in view
            .all()
            .filter(|node| view.kind(*node) == "call_expression" && front_shift(&view, *node) && !in_test(&view, *node))
        {
            check_call(&view, call, out);
        }
    }
}
