mod ascii;
mod callers;
mod guard;
mod lengths;
#[cfg(test)]
mod tests;

pub use callers::{Sites, passed};
pub use guard::guarded;
pub use lengths::{leads_back, leads_on, moves_on, starts_with};

use crate::rust::rules::support::{Origin, View, arguments, callee, declaration, origin, outer_function, receiver};

const SEARCHES: &[&str] = &["find", "rfind", "match_indices", "rmatch_indices"];
const BYTE_SEARCHES: &[&str] = &["position", "rposition"];
const HANDS_ON: &[&str] = &[
    "unwrap",
    "expect",
    "ok_or",
    "ok_or_else",
    "context",
    "filter",
    "next",
    "next_back",
    "last",
    "nth",
    "rev",
    "skip",
    "take",
];
const KEEPS_ITEMS: &[&str] = &["filter", "rev", "skip", "take", "take_while", "skip_while", "peekable"];
const DIVERGES: &[&str] = &["return_expression", "break_expression", "continue_expression"];

fn inside(view: &View, node: u32) -> Option<u32> {
    match view.kind(node) {
        "parenthesized_expression" | "try_expression" => view.children(node).first().copied(),
        "reference_expression" => view.field(node, "value"),
        _ => None,
    }
}

fn names(view: &View, pattern: u32) -> Vec<u32> {
    view.below(pattern)
        .filter(|inner| view.kind(*inner) == "identifier")
        .collect()
}

fn closure_of(view: &View, call: u32) -> Option<(u32, u32)> {
    let closure = arguments(view, call)
        .into_iter()
        .rfind(|argument| view.kind(*argument) == "closure_expression")?;
    Some((view.field(closure, "parameters")?, view.field(closure, "body")?))
}

fn ascii_closure(view: &View, call: u32) -> bool {
    closure_of(view, call).is_some_and(|(parameters, body)| {
        names(view, parameters)
            .last()
            .is_some_and(|element| ascii::tests(view, body, view.text(*element)))
    })
}

fn keeps_offset(view: &View, call: u32) -> bool {
    closure_of(view, call).is_some_and(|(parameters, body)| {
        names(view, parameters)
            .first()
            .is_some_and(|offset| view.text(*offset) == view.text(body))
    })
}

/// Whether the node is the length of `base`, or a variable that holds it.
pub fn is_length(view: &View, node: u32, base: &str) -> bool {
    let value = match view.kind(node) {
        "identifier" => bound_value(view, node, view.text(node)),
        _ => Some(node),
    };
    value.is_some_and(|value| {
        let measures = view.kind(value) == "call_expression" && callee(view, value) == Some("len");
        measures && receiver(view, value).is_some_and(|on| is_base(view, on, base) || is_bytes_of(view, on, base))
    })
}

fn fallback(view: &View, other: u32, width: usize, base: &str) -> Option<usize> {
    if view.text(other) == "0" || DIVERGES.contains(&view.kind(other)) {
        return Some(width);
    }
    match view.kind(other) {
        "closure_expression" => fallback(view, view.field(other, "body")?, width, base),
        "macro_invocation" => {
            let name = view.text(view.field(other, "macro")?);
            matches!(name, "panic" | "unreachable").then_some(width)
        }
        _ => is_length(view, other, base).then_some(0),
    }
}

fn matched_offset(view: &View, node: u32, base: &str) -> Option<usize> {
    let block = view.field(node, "body")?;
    let searched = view.field(node, "value")?;
    let mut width = anchor(view, searched, base)?;
    let mut kept = false;
    for arm in view.children(block) {
        let (pattern, value) = (view.field(*arm, "pattern")?, view.field(*arm, "value")?);
        if names(view, pattern)
            .iter()
            .any(|name| view.text(*name) == view.text(value))
        {
            kept = true;
        } else {
            width = width.min(fallback(view, value, width, base)?);
        }
    }
    kept.then_some(width)
}

fn is_base(view: &View, searched: u32, base: &str) -> bool {
    let text = view.text(searched).trim_start_matches('&');
    let prefix = text
        .strip_prefix(base)
        .is_some_and(|rest| rest.starts_with("[..") || rest == ".as_str()");
    text == base || prefix
}

fn char_offsets(view: &View, chain: u32, base: &str) -> bool {
    let mut at = chain;
    while view.kind(at) == "call_expression" {
        let (Some(name), Some(on)) = (callee(view, at), receiver(view, at)) else {
            return false;
        };
        if name == "char_indices" {
            return is_base(view, on, base);
        }
        if !KEEPS_ITEMS.contains(&name) {
            return false;
        }
        at = on;
    }
    false
}

pub fn anchor(view: &View, value: u32, base: &str) -> Option<usize> {
    if let Some(inner) = inside(view, value) {
        return anchor(view, inner, base);
    }
    if view.kind(value) == "match_expression" {
        return matched_offset(view, value, base);
    }
    if view.kind(value) != "call_expression" {
        return None;
    }
    let (name, on) = (callee(view, value)?, receiver(view, value)?);
    if name == "char_indices" {
        return is_base(view, on, base).then_some(0);
    }
    if matches!(name, "filter" | "find" | "rfind") && char_offsets(view, on, base) {
        return Some(usize::from(ascii_closure(view, value)));
    }
    if SEARCHES.contains(&name) && is_base(view, on, base) {
        let pattern = *arguments(view, value).first()?;
        let width = ascii::width(view.text(pattern)).unwrap_or(usize::from(ascii_closure(view, value)));
        return Some(width);
    }
    if BYTE_SEARCHES.contains(&name) {
        let found = byte_iterator(view, on, base)? == Skipped::No && ascii_closure(view, value);
        return found.then_some(1);
    }
    if matches!(name, "map" | "map_or" | "map_or_else") {
        let width = mapped(view, value, on, base)?;
        return match name {
            "map" => Some(width),
            _ => fallback(view, *arguments(view, value).first()?, width, base),
        };
    }
    match name {
        "unwrap_or" | "unwrap_or_else" => {
            fallback(view, *arguments(view, value).first()?, anchor(view, on, base)?, base)
        }
        "unwrap_or_default" => anchor(view, on, base),
        _ if HANDS_ON.contains(&name) => anchor(view, on, base),
        _ => None,
    }
}

fn mapped(view: &View, map: u32, on: u32, base: &str) -> Option<usize> {
    if let Some(width) = rebased(view, map, on, base) {
        return Some(width);
    }
    if keeps_offset(view, map) {
        return anchor(view, on, base);
    }
    restores_skip(view, map, on, base).then_some(1)
}

fn rebased(view: &View, map: u32, search: u32, base: &str) -> Option<usize> {
    let searches = view.kind(search) == "call_expression" && SEARCHES.contains(&callee(view, search)?);
    let searched = view
        .text(receiver(view, search).filter(|_| searches)?)
        .trim_start_matches('&');
    let from = searched.strip_prefix(base)?.strip_prefix('[')?.strip_suffix("..]")?;
    let (parameters, body) = closure_of(view, map)?;
    let found = view.text(*names(view, parameters).first()?);
    let body = view.text(body);
    let restored = body == format!("{from} + {found}") || body == format!("{found} + {from}");
    let pattern = *arguments(view, search).first()?;
    restored.then(|| ascii::width(view.text(pattern)).unwrap_or(0))
}

#[derive(PartialEq)]
enum Skipped<'f> {
    No,
    By(&'f str),
}

fn byte_iterator<'f>(view: &View<'f>, node: u32, base: &str) -> Option<Skipped<'f>> {
    if view.kind(node) != "call_expression" {
        return None;
    }
    let (name, on) = (callee(view, node)?, receiver(view, node)?);
    match name {
        "bytes" => is_base(view, on, base).then_some(Skipped::No),
        "iter" => is_bytes_of(view, on, base).then_some(Skipped::No),
        "skip" if byte_iterator(view, on, base)? == Skipped::No => {
            Some(Skipped::By(view.text(*arguments(view, node).first()?)))
        }
        _ => None,
    }
}

fn restores_skip(view: &View, map: u32, search: u32, base: &str) -> bool {
    let searches = view.kind(search) == "call_expression" && callee(view, search) == Some("position");
    let skipped = receiver(view, search).filter(|_| searches && ascii_closure(view, search));
    let Some(Skipped::By(skip)) = skipped.and_then(|on| byte_iterator(view, on, base)) else {
        return false;
    };
    closure_of(view, map).is_some_and(|(parameters, body)| {
        let restored = |found: &u32| view.text(body) == format!("{} + {skip}", view.text(*found));
        names(view, parameters).first().is_some_and(restored)
    })
}

fn visible(view: &View, holder: u32, used: u32) -> bool {
    view.kind(holder) != "let_declaration"
        || view
            .parent(holder)
            .is_some_and(|block| view.below(block).contains(&used))
}

/// The assignments to a variable in the function around `used`.
pub fn assignments(view: &View, used: u32, name: &str) -> Vec<u32> {
    let Some(function) = outer_function(view, used) else {
        return Vec::new();
    };
    let writes = |node: &u32| matches!(view.kind(*node), "assignment_expression" | "compound_assignment_expr");
    let all = view.below(function).filter(writes);
    all.filter(|node| view.field(*node, "left").is_some_and(|left| view.text(left) == name))
        .collect()
}

pub fn assigned(view: &View, scope: u32, name: &str, before: usize) -> bool {
    view.below(scope).any(|node| {
        let writes = matches!(view.kind(node), "assignment_expression" | "compound_assignment_expr");
        let target = writes.then(|| view.field(node, "left")).flatten();
        view.nodes[node as usize].end <= before && target.is_some_and(|left| view.text(left) == name)
    })
}

fn reassigned(view: &View, used: u32, name: &str) -> bool {
    outer_function(view, used).is_some_and(|function| assigned(view, function, name, usize::MAX))
}

pub fn bound_value(view: &View, used: u32, name: &str) -> Option<u32> {
    let holder = declaration(view, used, name).filter(|holder| visible(view, *holder, used))?;
    let (pattern, value) = (view.field(holder, "pattern")?, view.field(holder, "value")?);
    if view.kind(pattern) != "tuple_pattern" || view.kind(value) != "tuple_expression" {
        return Some(value);
    }
    let at = view
        .children(pattern)
        .iter()
        .position(|part| view.text(*part).trim_start_matches("mut ") == name)?;
    view.children(value).get(at).copied()
}

fn is_bytes_of(view: &View, node: u32, base: &str) -> bool {
    let value = match view.kind(node) {
        "identifier" => bound_value(view, node, view.text(node)),
        _ => Some(node),
    };
    value.is_some_and(|value| {
        let converts = view.kind(value) == "call_expression" && callee(view, value) == Some("as_bytes");
        converts && receiver(view, value).is_some_and(|on| is_base(view, on, base))
    })
}

pub fn of_name(view: &View, name: u32, base: &str) -> Option<usize> {
    let text = view.text(name);
    match origin(view, name, text) {
        Origin::Value(value) if !reassigned(view, name, text) => anchor(view, value, base),
        _ => None,
    }
}

pub fn width(view: &View, offset: u32, base: &str) -> Option<usize> {
    match view.kind(offset) {
        "identifier" => of_name(view, offset, base),
        _ => anchor(view, offset, base),
    }
}

pub fn offset_within(view: &View, from: u32, offset: u32, base: &str) -> bool {
    let rest = format!("{base}[{}..]", view.text(from));
    view.kind(offset) == "identifier" && of_name(view, offset, &rest).is_some()
}
