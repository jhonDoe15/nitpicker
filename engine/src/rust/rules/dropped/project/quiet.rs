//! Whether nothing is lost when the failure of a function of the project is dropped: nobody receives what it sends, it
//! has logged or stored the failure before it returns it, it only sets a value once, or it only writes where it is told.
use super::super::branches::{logs_failure, records_failure};
use super::super::sinks::{SENDS, is_channel};
use super::super::types::Types;
use crate::rust::rules::support::{View, arguments, callee, receiver};

const WRITES: &[&str] = &["write", "write_all", "write_fmt", "flush"];
const MACROS: &[&str] = &["write", "writeln"];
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
                return types.of_value(inner).is_some_and(|ty| is_channel(&ty));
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

/// Whether the block around a node logged or stored a failure before it got there.
fn told_before(view: &View, node: u32) -> bool {
    let mut at = node;
    while let Some(holder) = view.parent(at) {
        if view.kind(holder) == "block" {
            return view
                .children(holder)
                .iter()
                .take_while(|sibling| **sibling != at)
                .any(|earlier| logs_failure(view, *earlier) || records_failure(view, *earlier));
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
                || (text.starts_with("Err(") && (told_before(view, value) || guarded_by_send(view, types, value)))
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
        .any(|node| is_send(view, types, node) || logs_failure(view, node) || records_failure(view, node));
    speaks
        && view.below(body).all(|node| match view.kind(node) {
            "try_expression" => view.children(node).first().is_some_and(|inner| quiet(*inner)),
            "return_expression" => harmless(view, types, node),
            "macro_invocation" => {
                let name = view.field(node, "macro").map(|name| view.text(name));
                let bails = name.is_some_and(|name| name.ends_with("bail") || name.ends_with("ensure"));
                !bails || told_before(view, node)
            }
            _ => true,
        })
        && harmless(view, types, body)
}

/// Whether the only way to fail is that the value was set before: `get_or_init` or a `set` of a `static`, and no other
/// result handed on.
pub fn sets_once(view: &View, function: u32) -> bool {
    let Some(body) = view.field(function, "body") else {
        return false;
    };
    let once = |node: u32| {
        view.kind(node) == "call_expression"
            && match callee(view, node) {
                Some("get_or_init") => true,
                Some("set") => receiver(view, node).is_some_and(|cell| {
                    let name = view.text(cell);
                    name.chars().all(|letter| letter.is_uppercase() || letter == '_')
                }),
                _ => false,
            }
    };
    let handed = |node: u32| match view.kind(node) {
        "call_expression" => once(node) || receiver(view, node).is_some_and(once),
        _ => false,
    };
    view.below(body).any(once)
        && view.below(body).all(|node| view.kind(node) != "try_expression")
        && view.children(body).last().is_some_and(|tail| {
            let text = view.text(*tail);
            handed(*tail) || text.starts_with("if ") || text.starts_with("match ") || text.starts_with("Ok(")
        })
}

/// The names of the parameters that can be written to: a `&mut` one, or one whose type names `Write`.
fn parameters<'v>(view: &View<'v>, function: u32) -> Vec<&'v str> {
    view.field(function, "parameters")
        .map(|list| {
            view.children(list)
                .iter()
                .filter(|parameter| {
                    view.field(**parameter, "type").is_some_and(|written| {
                        let written = view.text(written);
                        written.starts_with("&mut ") || written.contains("Write")
                    })
                })
                .filter_map(|parameter| view.field(*parameter, "pattern"))
                .map(|pattern| view.text(pattern))
                .collect()
        })
        .unwrap_or_default()
}

/// Whether a node writes to one of `writers`, or hands one of them on to a function that does.
fn writes_to(view: &View, writers: &[&str], node: u32) -> bool {
    let is_writer = |value: u32| {
        let text = view.text(value).trim_start_matches('&').trim_start_matches("mut ");
        writers.contains(&text)
    };
    match view.kind(node) {
        "await_expression" | "expression_statement" => view
            .children(node)
            .first()
            .is_some_and(|inner| writes_to(view, writers, *inner)),
        "macro_invocation" => {
            let name = view.field(node, "macro").map(|name| view.text(name));
            let target = view
                .children(node)
                .last()
                .and_then(|list| view.children(*list).first().copied());
            name.is_some_and(|name| MACROS.contains(&name)) && target.is_some_and(is_writer)
        }
        "call_expression" => match receiver(view, node) {
            Some(inner) if callee(view, node).is_some_and(|name| WRITES.contains(&name)) => is_writer(inner),
            _ => arguments(view, node).iter().any(|argument| is_writer(*argument)),
        },
        _ => false,
    }
}

/// Whether every way the function can fail is writing where its caller told it to.
pub fn only_writes(view: &View, function: u32) -> bool {
    let Some(body) = view.field(function, "body") else {
        return false;
    };
    let writers = parameters(view, function);
    let tail_writes = view
        .children(body)
        .last()
        .is_some_and(|tail| view.text(*tail).starts_with("Ok(") || writes_to(view, &writers, *tail));
    tail_writes
        && view.below(body).any(|node| writes_to(view, &writers, node))
        && view.below(body).all(|node| match view.kind(node) {
            "try_expression" => view
                .children(node)
                .first()
                .is_some_and(|inner| writes_to(view, &writers, *inner)),
            "return_expression" => view.text(node).starts_with("return Ok("),
            _ => true,
        })
}
