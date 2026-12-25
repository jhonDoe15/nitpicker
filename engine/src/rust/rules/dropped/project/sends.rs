//! Whether nothing is lost when the failure of a function of the project is dropped: nobody receives what it sends, or
//! it has logged the failure before it returns it.
use super::super::branches::logs_failure;
use super::super::types::Types;
use crate::rust::rules::support::{View, callee, receiver};

const SENDS: &[&str] = &["send", "try_send", "blocking_send"];
const HANDING: &[&str] = &["map", "map_err", "inspect_err", "context", "with_context", "is_err"];
const TELLING: &[&str] = &["map_err", "inspect_err"];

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

/// Whether a chain of calls logs its failure on the way up.
fn logged_on_the_way(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "await_expression" => view
            .children(node)
            .first()
            .is_some_and(|inner| logged_on_the_way(view, *inner)),
        "call_expression" => {
            let (Some(name), Some(inner)) = (callee(view, node), receiver(view, node)) else {
                return false;
            };
            let tells = TELLING.contains(&name) && view.below(node).any(|below| logs_failure(view, below));
            tells || (HANDING.contains(&name) && logged_on_the_way(view, inner))
        }
        _ => false,
    }
}

fn guarded_by_send(view: &View, types: &Types, node: u32) -> bool {
    let mut at = view.parent(node);
    while let Some(holder) = at {
        let condition = view.field(holder, "condition");
        if view.kind(holder) == "if_expression" && condition.is_some_and(|test| is_send(view, types, test)) {
            return true;
        }
        at = view.parent(holder);
    }
    false
}

/// Whether the block around a node logged a failure before it got there.
fn logged_before(view: &View, node: u32) -> bool {
    let mut at = node;
    while let Some(holder) = view.parent(at) {
        if view.kind(holder) == "block" {
            return view
                .children(holder)
                .iter()
                .take_while(|sibling| **sibling != at)
                .any(|earlier| logs_failure(view, *earlier));
        }
        at = holder;
    }
    false
}

/// Whether a returned value can carry no failure that nobody was told of.
fn harmless(view: &View, types: &Types, value: u32) -> bool {
    match view.kind(value) {
        "block" | "else_clause" | "return_expression" | "expression_statement" => view
            .children(value)
            .last()
            .is_some_and(|inner| harmless(view, types, *inner)),
        "match_expression" => view.field(value, "body").is_some_and(|body| {
            view.children(body)
                .iter()
                .filter_map(|arm| view.field(*arm, "value"))
                .all(|arm| harmless(view, types, arm))
        }),
        "if_expression" => ["consequence", "alternative"]
            .iter()
            .all(|side| view.field(value, side).is_none_or(|taken| harmless(view, types, taken))),
        _ => {
            let text = view.text(value);
            text.starts_with("Ok(")
                || is_send(view, types, value)
                || logged_on_the_way(view, value)
                || (text.starts_with("Err(") && (logged_before(view, value) || guarded_by_send(view, types, value)))
        }
    }
}

/// Whether every way the function can fail is a send or is logged.
pub fn nothing_lost(view: &View, types: &Types, function: u32) -> bool {
    let Some(body) = view.field(function, "body") else {
        return false;
    };
    let quiet = |node: u32| is_send(view, types, node) || logged_on_the_way(view, node);
    let speaks = view
        .below(body)
        .any(|node| is_send(view, types, node) || logs_failure(view, node));
    speaks
        && view.below(body).all(|node| match view.kind(node) {
            "try_expression" => view.children(node).first().is_some_and(|inner| quiet(*inner)),
            "return_expression" => harmless(view, types, node),
            "macro_invocation" => {
                let name = view.field(node, "macro").map(|name| view.text(name));
                let bails = name.is_some_and(|name| name.ends_with("bail") || name.ends_with("ensure"));
                !bails || logged_before(view, node)
            }
            _ => true,
        })
        && harmless(view, types, body)
}
