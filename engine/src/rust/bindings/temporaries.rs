//! Guards no binding holds, such as `m.lock().unwrap().push(x)` or a `match` on
//! `m.lock().unwrap().get(k)`: each lives to the end of its statement, its `if` or `while`
//! condition, its `match`, or its `if let` by the edition's rules.
use super::hints::{Guard, Hint, Known, Typer, unwraps};
use super::context::BODIES;
use super::{Edition, End, Live};
use crate::rust::rules::support::View;

/// Expressions that hand on the guard of the expression inside them.
const PASSING: &[&str] = &["try_expression", "await_expression", "parenthesized_expression"];

/// A guard no binding holds, with the written type of what it was taken from.
#[derive(Clone, Debug, PartialEq)]
pub struct Temporary {
    /// The call that returns the guard.
    pub node: u32,
    pub guard: Guard,
    pub of: String,
    pub live: Live,
}

/// The guard temporaries of a file, in document order.
pub fn collect(view: &View, typer: &Typer, known: Known, edition: Edition) -> Vec<Temporary> {
    let mut found = Vec::new();
    for node in view.all() {
        let Some(Hint::Guard(guard, of)) = typer.guard(node, known) else { continue };
        let top = top(view, node);
        if bound(view, top) {
            continue;
        }
        let start = view.nodes[node as usize].start;
        let live = Live { start, end: dropped_at(view, top, edition), by: End::Statement };
        found.push(Temporary { node, guard, of, live });
    }
    found
}

/// The outermost expression still holding the guard a call returns: `?`, `.await`, parentheses
/// and `unwrap`-like calls hand it on.
fn top(view: &View, node: u32) -> u32 {
    let mut at = node;
    loop {
        let field = view.parent(at).filter(|field| view.kind(*field) == "field_expression");
        let call = field.and_then(|field| view.parent(field)).filter(|call| unwraps(view, *call));
        let parent = view.parent(at).filter(|parent| PASSING.contains(&view.kind(*parent)));
        match call.or(parent) {
            Some(outer) => at = outer,
            None => return at,
        }
    }
}

/// Whether a `let` binds the guard to a name, so the binding's liveness covers it, or an
/// assignment moves it into a binding.
fn bound(view: &View, top: u32) -> bool {
    let parent = view.parent(top);
    let assigned = parent.filter(|parent| view.kind(*parent) == "assignment_expression");
    if assigned.is_some_and(|assignment| view.field(assignment, "right") == Some(top)) {
        return true;
    }
    let holder = parent.filter(|holder| view.kind(*holder) == "let_declaration");
    let holder = holder.filter(|holder| view.field(*holder, "value") == Some(top));
    let pattern = holder.and_then(|holder| view.field(holder, "pattern"));
    pattern.is_some_and(|pattern| view.kind(pattern) == "identifier")
}

/// Where a temporary made in `top` is dropped.
fn dropped_at(view: &View, top: u32, edition: Edition) -> usize {
    let end = |id: u32| view.nodes[id as usize].end;
    let mut at = top;
    while let Some(parent) = view.parent(at) {
        let field = view.nodes[at as usize].field;
        let condition = field == Some("condition");
        let scrutinee = matches!(view.kind(at), "let_condition" | "let_chain");
        let borrowed = view.kind(at) == "reference_expression" && field == Some("value");
        match view.kind(parent) {
            "if_expression" if condition && scrutinee => {
                let block = view.field(parent, "consequence").filter(|_| edition == Edition::E2024);
                return end(block.unwrap_or(parent));
            }
            "if_expression" | "while_expression" if condition && !scrutinee => return end(at),
            "while_expression" if condition => return end(parent),
            "match_expression" if field == Some("value") => return end(parent),
            "let_declaration" if borrowed => {
                return view.parent(parent).map_or(end(parent), end);
            }
            "expression_statement" | "let_declaration" | "block" => return end(parent),
            kind if BODIES.contains(&kind) => return end(at),
            _ => at = parent,
        }
    }
    end(at)
}
