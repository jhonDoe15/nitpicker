use super::sources::{DEPTH, tainted};
use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, arguments, callee, receiver};

const LIMITS: &[&str] = &["min", "clamp", "contains", "filter"];

const CHECKS: &[&str] = &["check", "valid", "limit", "bound", "verify", "ensure", "guard"];

const COMPARISONS: &[&str] = &["<", "<=", ">", ">=", "==", "!="];

fn reads(view: &View, bindings: &Bindings, node: u32, held: &[u32]) -> bool {
    view.below(node)
        .any(|inner| bindings.resolve(inner).is_some_and(|read| held.contains(&read.node)))
}

fn limits(view: &View, bindings: &Bindings, node: u32, held: &[u32]) -> bool {
    let reads = |at: u32| reads(view, bindings, at, held);
    match view.kind(node) {
        "binary_expression" => {
            let operator = view.marks(node);
            let sides = [view.field(node, "left"), view.field(node, "right")];
            let zero = sides.into_iter().flatten().any(|side| view.text(side) == "0");
            COMPARISONS.contains(&operator.trim()) && !zero && reads(node)
        }
        "call_expression" => {
            let Some(name) = callee(view, node) else { return false };
            let given = arguments(view, node);
            let on = receiver(view, node);
            let limiting = LIMITS.contains(&name) && (on.is_some_and(reads) || given.iter().any(|one| reads(*one)));
            let checking = !name.starts_with("checked_")
                && CHECKS.iter().any(|word| name.contains(word))
                && given.iter().any(|one| reads(*one));
            limiting || checking || (on.is_none() && refuses(view, node) && given.iter().any(|one| reads(*one)))
        }
        "macro_invocation" => {
            let name = view.field(node, "macro").map_or("", |name| view.text(name));
            (name.contains("assert") || name.contains("ensure")) && reads(node)
        }
        "match_expression" => {
            let ranged = view.below(node).any(|inner| view.kind(inner) == "range_pattern");
            ranged && view.field(node, "value").is_some_and(reads)
        }
        _ => false,
    }
}

pub fn bounded(view: &View, bindings: &Bindings, body: u32, sink: u32, held: &[u32]) -> bool {
    let before = view.nodes[sink as usize].start;
    let earlier: Vec<u32> = view
        .below(body)
        .filter(|node| view.nodes[*node as usize].start < before)
        .collect();
    if held.is_empty() {
        return false;
    }
    let mut derived = held.to_vec();
    for node in &earlier {
        let (Some(pattern), Some(value)) = (view.field(*node, "pattern"), view.field(*node, "value")) else {
            continue;
        };
        let computed = view.kind(*node) == "let_declaration"
            && tainted(view, bindings, value, DEPTH).is_some_and(|found| found.held.iter().any(|id| held.contains(id)));
        if computed {
            derived.push(pattern);
        }
    }
    earlier.iter().any(|node| limits(view, bindings, *node, &derived))
}

fn refuses(view: &View, call: u32) -> bool {
    view.parent(call)
        .filter(|tried| view.kind(*tried) == "try_expression")
        .and_then(|tried| view.parent(tried))
        .is_some_and(|statement| view.kind(statement) == "expression_statement")
}
