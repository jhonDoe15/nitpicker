use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, arguments, callee, receiver};

const LIMITS: &[&str] = &["min", "clamp", "contains", "filter", "take"];

const CHECKS: &[&str] = &["check", "valid", "limit", "bound", "verify", "ensure", "guard"];

const COMPARISONS: &[&str] = &["<", "<=", ">", ">=", "==", "!="];

fn reads(view: &View, bindings: &Bindings, node: u32, held: &[u32]) -> bool {
    view.below(node).any(|inner| bindings.resolve(inner).is_some_and(|read| held.contains(&read.node)))
}

fn limits(view: &View, bindings: &Bindings, node: u32, held: &[u32]) -> bool {
    let reads = |at: u32| reads(view, bindings, at, held);
    match view.kind(node) {
        "binary_expression" => {
            let operator = view.marks(node);
            let zero = view.field(node, "right").is_some_and(|right| view.text(right) == "0");
            COMPARISONS.contains(&operator.trim()) && !zero && reads(node)
        }
        "call_expression" => {
            let Some(name) = callee(view, node) else { return false };
            let given = arguments(view, node);
            let on = receiver(view, node);
            let limiting = LIMITS.contains(&name) && (on.is_some_and(reads) || given.iter().any(|one| reads(*one)));
            let checking = CHECKS.iter().any(|word| name.contains(word)) && given.iter().any(|one| reads(*one));
            limiting || checking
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
    !held.is_empty()
        && view.below(body).any(|node| view.nodes[node as usize].start < before && limits(view, bindings, node, held))
}
