use super::value::{Context, Key, bare};
use crate::rust::bindings::Hint;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::per_item::shape::exits::jump_after;
use crate::rust::rules::per_item::shape::fixed;
use crate::rust::rules::support::{PER_ELEMENT, View, callee, holder_value, receiver};
use std::collections::HashSet;

const CONSUMERS: &[&str] = &["try_for_each", "try_fold", "flat_map", "for_each_concurrent"];
const WAITS: &[&str] = &[
    "recv",
    "recv_timeout",
    "blocking_recv",
    "sleep",
    "tick",
    "accept",
    "read_line",
    "wait",
    "wait_timeout",
    "park",
    "read_event",
    "read_key",
    "next_event",
    "poll",
];
const REQUESTS: &[&str] = &["send", "call"];
const LIVE: &[&str] = &[
    "Receiver",
    "Stdin",
    "stdin",
    "ChildStdout",
    "ChildStderr",
    ".stdout",
    ".stderr",
    "TcpStream",
    "UnixStream",
    "channel(",
    "channel::<",
    "unbounded",
    "bounded(",
    "incoming(",
    "accept(",
];
const SEEKS: &[&str] = &["seek", "seek_relative", "rewind", "stream_position"];
const PERSISTS: &[&str] = &["flush", "sync_all", "sync_data"];

fn walked(view: &View, closure: u32) -> Option<u32> {
    let list = view.parent(closure).filter(|list| view.kind(*list) == "arguments")?;
    let call = view.parent(list)?;
    let name = callee(view, call)?;
    let over = receiver(view, call)?;
    let each = PER_ELEMENT.contains(&name) || CONSUMERS.contains(&name);
    let text = view.text(over);
    let many = [
        ".iter()",
        ".iter_mut()",
        ".into_iter()",
        ".lines()",
        ".chars()",
        ".keys()",
        ".values()",
        "..",
    ]
    .iter()
    .any(|source| text.contains(source));
    (each && many).then_some(over)
}

fn over(view: &View, around: u32) -> Option<u32> {
    match view.kind(around) {
        "for_expression" => view.field(around, "value"),
        "while_expression" => view.field(around, "condition"),
        "closure_expression" => walked(view, around),
        _ => None,
    }
}

fn jump_on_success(view: &View, matched: u32) -> Option<&'static str> {
    let parent = view
        .parent(matched)
        .filter(|parent| view.kind(*parent) == "match_expression")?;
    view.field(parent, "value").filter(|value| *value == matched)?;
    let mut arms = view.below(parent).filter(|node| view.kind(*node) == "match_arm");
    let success = arms.find(|arm| {
        view.field(*arm, "pattern")
            .is_some_and(|at| view.text(at).starts_with("Ok("))
    })?;
    let value = view.field(success, "value")?;
    let last = view
        .children(value)
        .last()
        .copied()
        .filter(|_| view.kind(value) == "block")
        .unwrap_or(value);
    let inner = view
        .children(last)
        .first()
        .copied()
        .filter(|_| view.kind(last) == "expression_statement");
    let kind = view.kind(inner.unwrap_or(last));
    ["return_expression", "break_expression"]
        .into_iter()
        .find(|jump| kind == *jump)
}

pub fn around(view: &View, node: u32, born: Option<u32>) -> Vec<u32> {
    let mut found = Vec::new();
    let mut at = node;
    let mut left = None;
    while let Some(outer) = view.parent(at) {
        if view.kind(outer) == "function_item" || born.is_some_and(|born| view.below(outer).contains(&born)) {
            break;
        }
        left = left
            .or_else(|| jump_after(view, at))
            .or_else(|| jump_on_success(view, at));
        let turns = match view.kind(outer) {
            "while_expression" | "loop_expression" => true,
            "for_expression" => {
                view.nodes[at as usize].field == Some("body")
                    && view.field(outer, "value").is_some_and(|value| !fixed(view, value))
            }
            "closure_expression" => walked(view, outer).is_some_and(|walked| !fixed(view, walked)),
            _ => false,
        };
        let looping = matches!(
            view.kind(outer),
            "while_expression" | "loop_expression" | "for_expression"
        );
        match left.filter(|_| looping) {
            Some("return_expression") => break,
            Some(_) => left = None,
            None if turns => found.push(outer),
            None => {}
        }
        at = outer;
    }
    found
}

fn field_type<'f>(view: &View<'f>, field: u32) -> Option<&'f str> {
    view.field(field, "value").filter(|on| view.text(*on) == "self")?;
    let name = view.text(view.field(field, "field")?);
    let declared = view.all().find(|node| {
        view.kind(*node) == "field_declaration"
            && view.field(*node, "name").is_some_and(|other| view.text(other) == name)
    })?;
    view.field(declared, "type").map(|written| view.text(written))
}

fn says_live(text: &str) -> bool {
    LIVE.iter().any(|word| text.contains(word))
}

fn live(context: &Context, source: u32, seen: &mut HashSet<u32>) -> bool {
    let view = context.view;
    says_live(view.text(source))
        || view.below(source).any(|node| {
            if view.kind(node) == "field_expression" {
                return field_type(view, node).is_some_and(says_live);
            }
            let Some(binding) = context.bindings.resolve(node) else {
                return false;
            };
            if !seen.insert(binding.node) {
                return false;
            }
            let typed = matches!(&binding.hint, Hint::Written(written) if says_live(written));
            typed || holder_value(view, binding.holder).is_some_and(|value| live(context, value, seen))
        })
}

fn for_the_file(context: &Context, awaited: u32) -> bool {
    let call = bare(context.view, awaited);
    let given = receiver(context.view, call).into_iter().chain(context.arguments(call));
    given.into_iter().any(|one| context.file(one).is_some())
}

fn waiting_call(context: &Context, call: u32) -> bool {
    let view = context.view;
    let name = callee(view, call).unwrap_or_default();
    let request = REQUESTS.contains(&name) && context.arguments(call).is_empty();
    let terminal = || resolved(view, call).is_some_and(|path| path.contains("::event::read"));
    let fetch = || {
        let path = resolved(view, call);
        path.is_some_and(|path| path.starts_with("reqwest::blocking::") && path.ends_with("::get"))
    };
    let next_live = || {
        let on = receiver(view, call).filter(|_| name == "next");
        on.is_some_and(|on| live(context, on, &mut HashSet::new()))
    };
    WAITS.contains(&name) || request || terminal() || fetch() || next_live()
}

pub fn waits(context: &Context, loops: &[u32]) -> bool {
    let view = context.view;
    loops.iter().any(|around| {
        over(view, *around).is_some_and(|source| live(context, source, &mut HashSet::new()))
            || view.below(*around).any(|node| match view.kind(node) {
                "await_expression" => view
                    .children(node)
                    .first()
                    .is_some_and(|inner| !for_the_file(context, *inner)),
                "call_expression" => waiting_call(context, node),
                _ => false,
            })
    })
}

fn seeks_within(context: &Context, call: u32, key: &Key) -> bool {
    let view = context.view;
    let lent = context
        .arguments(call)
        .into_iter()
        .any(|one| context.subject(one).is_some_and(|one| one.key == *key));
    let Some(name) = callee(view, call).filter(|_| lent) else {
        return false;
    };
    view.all().any(|node| {
        view.kind(node) == "function_item"
            && view.field(node, "name").is_some_and(|other| view.text(other) == name)
            && view.below(node).any(|inner| {
                view.kind(inner) == "call_expression" && callee(view, inner).is_some_and(|inner| SEEKS.contains(&inner))
            })
    })
}

pub fn placed_on_purpose(context: &Context, loops: &[u32], key: &Key) -> bool {
    let view = context.view;
    let on_it = |around: u32, names: &[&str]| {
        view.below(around).any(|node| {
            view.kind(node) == "call_expression"
                && callee(view, node).is_some_and(|name| names.contains(&name))
                && receiver(view, node)
                    .and_then(|on| context.subject(on))
                    .is_some_and(|on| on.key == *key)
        })
    };
    let helper_seeks = |around: u32| {
        view.below(around)
            .any(|node| view.kind(node) == "call_expression" && seeks_within(context, node, key))
    };
    loops.first().is_some_and(|inner| on_it(*inner, PERSISTS))
        || loops
            .iter()
            .any(|around| on_it(*around, SEEKS) || helper_seeks(*around))
}

pub fn persists(context: &Context, body: u32, key: &Key) -> bool {
    let view = context.view;
    view.below(body).any(|node| {
        view.kind(node) == "call_expression"
            && callee(view, node).is_some_and(|name| PERSISTS.contains(&name) || SEEKS.contains(&name))
            && receiver(view, node)
                .and_then(|on| context.subject(on))
                .is_some_and(|on| on.key == *key)
    })
}
