//! Whether all a function of the project can fail at is removing a file or a folder, which is silent on its own.
use super::super::sinks::path_of;
use super::super::types::standard;
use crate::rust::rules::support::{View, callee, receiver};

const REMOVALS: &[&str] = &["fs::remove_file", "fs::remove_dir", "fs::remove_dir_all"];
const HANDING: &[&str] = &["map", "map_err", "inspect_err", "context", "with_context", "or_else"];

/// Whether an expression is a call that removes a file or a folder.
pub fn is_removal(view: &View, node: u32) -> bool {
    path_of(view, node).is_some_and(|path| standard(&path).is_some_and(|(rest, _)| REMOVALS.contains(&rest)))
}

fn removes(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "await_expression" => view.children(node).first().is_some_and(|inner| removes(view, *inner)),
        "call_expression" => {
            if path_of(view, node).is_some() {
                return is_removal(view, node);
            }
            let handed = callee(view, node).is_some_and(|name| HANDING.contains(&name));
            handed && receiver(view, node).is_some_and(|inner| removes(view, inner))
        }
        _ => false,
    }
}

/// Whether an arm of a `match` on a removal answers success or hands the removal's own result on.
fn answers(view: &View, arm: u32) -> bool {
    let Some(value) = view.field(arm, "value") else {
        return false;
    };
    let text = view.text(value);
    let pattern = view
        .field(arm, "pattern")
        .map(|pattern| view.text(pattern))
        .unwrap_or_default();
    text.starts_with("Ok(") || pattern == text || (text.starts_with("Err(") && pattern.starts_with(text))
}

fn harmless(view: &View, value: u32) -> bool {
    match view.kind(value) {
        "block" | "else_clause" | "return_expression" | "expression_statement" => {
            view.children(value).last().is_some_and(|inner| harmless(view, *inner))
        }
        "match_expression" => {
            view.field(value, "value").is_some_and(|matched| removes(view, matched))
                && view.field(value, "body").is_some_and(|body| {
                    view.children(body)
                        .iter()
                        .filter(|arm| view.kind(**arm) == "match_arm")
                        .all(|arm| answers(view, *arm))
                })
        }
        "if_expression" => ["consequence", "alternative"]
            .iter()
            .all(|side| view.field(value, side).is_none_or(|taken| harmless(view, taken))),
        _ => view.text(value).starts_with("Ok(") || removes(view, value),
    }
}

pub fn only_removes(view: &View, function: u32) -> bool {
    let Some(body) = view.field(function, "body") else {
        return false;
    };
    view.below(body).any(|node| removes(view, node))
        && view.below(body).all(|node| match view.kind(node) {
            "try_expression" => view.children(node).first().is_some_and(|inner| removes(view, *inner)),
            "return_expression" => harmless(view, node),
            _ => true,
        })
        && harmless(view, body)
}
