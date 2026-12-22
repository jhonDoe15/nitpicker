mod ascii;
mod guard;

pub use guard::guarded;

use crate::rust::rules::support::{Origin, View, arguments, callee, declaration, origin, receiver};

const SEARCHES: &[&str] = &["find", "rfind", "match_indices", "rmatch_indices"];
const BYTE_SEARCHES: &[&str] = &["position", "rposition"];
const HANDS_ON: &[&str] = &[
    "unwrap",
    "expect",
    "unwrap_or",
    "unwrap_or_else",
    "unwrap_or_default",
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

fn inside(view: &View, node: u32) -> Option<u32> {
    match view.kind(node) {
        "parenthesized_expression" | "try_expression" => view.children(node).first().copied(),
        "reference_expression" => view.field(node, "value"),
        _ => None,
    }
}

fn names(view: &View, pattern: u32) -> Vec<u32> {
    view.below(pattern).filter(|inner| view.kind(*inner) == "identifier").collect()
}

fn closure_of(view: &View, call: u32) -> Option<(u32, u32)> {
    let closure = arguments(view, call).into_iter().rfind(|argument| view.kind(*argument) == "closure_expression")?;
    Some((view.field(closure, "parameters")?, view.field(closure, "body")?))
}

fn ascii_closure(view: &View, call: u32) -> bool {
    closure_of(view, call).is_some_and(|(parameters, body)| {
        names(view, parameters).last().is_some_and(|element| ascii::tests(view, body, view.text(*element)))
    })
}

fn keeps_offset(view: &View, call: u32) -> bool {
    closure_of(view, call).is_some_and(|(parameters, body)| {
        names(view, parameters).first().is_some_and(|offset| view.text(*offset) == view.text(body))
    })
}

fn matched_offset(view: &View, node: u32) -> Option<u32> {
    let block = view.field(node, "body")?;
    let identity = view.children(block).iter().any(|arm| {
        let (Some(pattern), Some(value)) = (view.field(*arm, "pattern"), view.field(*arm, "value")) else {
            return false;
        };
        names(view, pattern).iter().any(|name| view.text(*name) == view.text(value))
    });
    identity.then(|| view.field(node, "value")).flatten()
}

fn is_base(view: &View, searched: u32, base: &str) -> bool {
    let text = view.text(searched).trim_start_matches('&');
    let prefix = text.strip_prefix(base).is_some_and(|rest| rest.starts_with("[..") || rest == ".as_str()");
    text == base || prefix
}

fn char_offsets(view: &View, chain: u32) -> Option<u32> {
    let mut at = chain;
    while view.kind(at) == "call_expression" {
        if callee(view, at) == Some("char_indices") {
            return receiver(view, at);
        }
        at = receiver(view, at)?;
    }
    None
}

pub fn anchor(view: &View, value: u32, base: &str) -> Option<usize> {
    if let Some(inner) = inside(view, value) {
        return anchor(view, inner, base);
    }
    if view.kind(value) == "match_expression" {
        return anchor(view, matched_offset(view, value)?, base);
    }
    if view.kind(value) != "call_expression" {
        return None;
    }
    let (name, on) = (callee(view, value)?, receiver(view, value)?);
    let filtered = matches!(name, "filter" | "find" | "rfind") && ascii_closure(view, value);
    if filtered && char_offsets(view, on).is_some_and(|searched| is_base(view, searched, base)) {
        return Some(1);
    }
    if SEARCHES.contains(&name) && is_base(view, on, base) {
        let pattern = *arguments(view, value).first()?;
        return ascii::width(view.text(pattern)).or_else(|| ascii_closure(view, value).then_some(1));
    }
    if BYTE_SEARCHES.contains(&name) {
        let found = byte_iterator(view, on, base)? == Skipped::No && ascii_closure(view, value);
        return found.then_some(1);
    }
    if matches!(name, "map" | "map_or" | "map_or_else") {
        if let Some(width) = rebased(view, value, on, base) {
            return Some(width);
        }
        if keeps_offset(view, value) {
            return anchor(view, on, base);
        }
        return restores_skip(view, value, on, base).then_some(1);
    }
    HANDS_ON.contains(&name).then(|| anchor(view, on, base)).flatten()
}

fn rebased(view: &View, map: u32, search: u32, base: &str) -> Option<usize> {
    let searches = view.kind(search) == "call_expression" && SEARCHES.contains(&callee(view, search)?);
    let searched = view.text(receiver(view, search).filter(|_| searches)?).trim_start_matches('&');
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
    let Some(Skipped::By(skip)) = skipped.and_then(|on| byte_iterator(view, on, base)) else { return false };
    closure_of(view, map).is_some_and(|(parameters, body)| {
        let restored = |found: &u32| view.text(body) == format!("{} + {skip}", view.text(*found));
        names(view, parameters).first().is_some_and(restored)
    })
}

pub fn bound_value(view: &View, used: u32, name: &str) -> Option<u32> {
    let holder = declaration(view, used, name)?;
    let (pattern, value) = (view.field(holder, "pattern")?, view.field(holder, "value")?);
    if view.kind(pattern) != "tuple_pattern" || view.kind(value) != "tuple_expression" {
        return Some(value);
    }
    let at = view.children(pattern).iter().position(|part| view.text(*part).trim_start_matches("mut ") == name)?;
    view.children(value).get(at).copied()
}

pub fn holds_bytes(view: &View, used: u32, name: &str) -> bool {
    bound_value(view, used, name).is_some_and(|value| {
        view.kind(value) == "call_expression" && callee(view, value) == Some("as_bytes")
    })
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

pub fn width(view: &View, offset: u32, base: &str) -> Option<usize> {
    match view.kind(offset) {
        "identifier" => match origin(view, offset, view.text(offset)) {
            Origin::Value(value) => anchor(view, value, base),
            _ => None,
        },
        _ => anchor(view, offset, base),
    }
}

pub fn offset_within(view: &View, from: u32, offset: u32, base: &str) -> bool {
    if view.kind(offset) != "identifier" {
        return false;
    }
    let Origin::Value(value) = origin(view, offset, view.text(offset)) else { return false };
    let rest = format!("{base}[{}..]", view.text(from));
    view.below(value).filter(|inner| view.kind(*inner) == "call_expression").any(|call| {
        let offsets = callee(view, call).is_some_and(|name| name == "char_indices" || SEARCHES.contains(&name));
        offsets && receiver(view, call).is_some_and(|on| view.text(on).trim_start_matches('&') == rest)
    })
}
