//! Whether a function of the project fails only because nobody receives what it sends, which is a normal end.
use super::types::Types;
use crate::rust::rules::support::{View, callee, receiver};

const SENDS: &[&str] = &["send", "try_send", "blocking_send"];
const HANDING: &[&str] = &["map", "map_err", "inspect_err", "context", "with_context", "is_err"];

fn is_send(view: &View, types: &Types, node: u32) -> bool {
    match view.kind(node) {
        "await_expression" => view
            .children(node)
            .first()
            .is_some_and(|inner| is_send(view, types, *inner)),
        "call_expression" => {
            let (Some(name), Some(inner)) = (callee(view, node), receiver(view, node)) else {
                return false;
            };
            if SENDS.contains(&name) {
                return types.of_value(inner).is_some_and(|ty| ty.ends_with("Sender"));
            }
            HANDING.contains(&name) && is_send(view, types, inner)
        }
        _ => false,
    }
}

/// Whether a returned value can carry no failure but that of a send.
fn harmless(view: &View, types: &Types, value: u32) -> bool {
    let text = view.text(value);
    let guarded = || {
        let mut at = view.parent(value);
        while let Some(holder) = at {
            let condition = view.field(holder, "condition");
            if view.kind(holder) == "if_expression" && condition.is_some_and(|test| is_send(view, types, test)) {
                return true;
            }
            at = view.parent(holder);
        }
        false
    };
    text.starts_with("Ok(") || is_send(view, types, value) || (text.starts_with("Err(") && guarded())
}

/// Whether every way the function can fail is a send.
pub fn only_sends(view: &View, types: &Types, function: u32) -> bool {
    let Some(body) = view.field(function, "body") else {
        return false;
    };
    let mut sends = false;
    for node in view.below(body) {
        sends |= is_send(view, types, node);
        let harmful = match view.kind(node) {
            "try_expression" => view
                .children(node)
                .first()
                .is_none_or(|inner| !is_send(view, types, *inner)),
            "return_expression" => view
                .children(node)
                .first()
                .is_none_or(|value| !harmless(view, types, *value)),
            "macro_invocation" => view
                .field(node, "macro")
                .is_some_and(|name| view.text(name).ends_with("bail") || view.text(name).ends_with("ensure")),
            _ => false,
        };
        if harmful {
            return false;
        }
    }
    let tail = view.children(body).last().copied();
    sends
        && tail.is_some_and(|tail| {
            matches!(view.kind(tail), "expression_statement" | "if_expression") || harmless(view, types, tail)
        })
}
