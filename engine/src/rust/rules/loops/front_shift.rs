//! `no-vec-front-shift-in-loop` (#3995): `v.remove(0)` or `v.insert(0, x)` inside a loop, on a vector declared
//! outside it: a work list drained from the front, or leading items stripped or prepended one at a time. Each call
//! shifts every element, so n passes cost O(n^2). clippy's `manual_while_let_some` only covers `pop()`.
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{LOOPS, View, arguments, bound_within, callee, declaration, in_test, receiver, report};

/// The rule id, as `rust-rules/<id>` names it.
pub const ID: &str = "no-vec-front-shift-in-loop";
/// Declared types whose front is cheap to change (`VecDeque`), whose length is small and fixed, or whose `insert`
/// takes a key, not a position.
const SKIPPED: &[&str] = &["VecDeque", "SmallVec", "smallvec!", "ArrayVec", "TinyVec", "HashMap", "BTreeMap", "IndexMap", "HashSet", "BTreeSet", "IndexSet"];

/// Reports `remove(0)` and `insert(0, _)` on a vector that outlives the loop calling it.
pub struct VecFrontShift;

/// Whether a call removes or inserts at position 0: `remove(0)` or `insert(0, x)`.
fn front_shift(view: &View, call: u32) -> bool {
    let given = arguments(view, call);
    let at_front = given.first().is_some_and(|first| view.kind(*first) == "integer_literal" && view.text(*first) == "0");
    at_front && matches!((callee(view, call), given.len()), (Some("remove"), 1) | (Some("insert"), 2))
}

/// The innermost loop that runs a node on each pass: its body or condition, a closure in them included. The
/// collection a `for` walks is read once, so a node there belongs to the loops around that `for`.
fn enclosing_loop(view: &View, node: u32) -> Option<u32> {
    let mut at = node;
    while let Some(outer) = view.parent(at).filter(|outer| view.kind(*outer) != "function_item") {
        let walked_once = view.kind(outer) == "for_expression" && view.nodes[at as usize].field == Some("value");
        if LOOPS.contains(&view.kind(outer)) && !walked_once {
            return Some(outer);
        }
        at = outer;
    }
    None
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
    let written = |holder: u32| ["type", "value"].into_iter().filter_map(|field| view.field(holder, field)).map(|part| view.text(part)).collect::<Vec<_>>();
    declaration(view, variable, view.text(variable)).is_some_and(|holder| written(holder).iter().any(|text| SKIPPED.iter().any(|name| text.contains(name))))
}

fn check_call(view: &View, call: u32, out: &mut Vec<Finding>) {
    let Some(on) = receiver(view, call) else { return };
    let Some(variable) = root(view, on) else { return };
    let Some(pass) = enclosing_loop(view, call) else { return };
    let fresh = view.kind(variable) == "identifier" && bound_within(view, pass, variable, view.text(variable));
    if fresh || on == variable && skipped_type(view, variable) {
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
        for call in view.all().filter(|node| view.kind(*node) == "call_expression" && front_shift(&view, *node) && !in_test(&view, *node)) {
            check_call(&view, call, out);
        }
    }
}
