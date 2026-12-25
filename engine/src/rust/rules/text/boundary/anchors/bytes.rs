//! Offsets found by walking the bytes of a string or a part of it, or by asking for a byte at each place of a range.
use super::super::{closure_of, is_base, is_bytes_of, names};
use super::{SEARCHES, ascii, ascii_closure};
use crate::rust::rules::support::{View, arguments, callee, receiver};

#[derive(PartialEq)]
pub enum Skipped<'f> {
    No,
    By(&'f str),
}

pub fn byte_iterator<'f>(view: &View<'f>, node: u32, base: &str) -> Option<Skipped<'f>> {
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

pub fn restores_skip(view: &View, map: u32, search: u32, base: &str) -> bool {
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

/// Whether a node is a range of numbers, forwards or backwards.
fn is_range(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "range_expression" => true,
        "parenthesized_expression" => view.children(node).first().is_some_and(|inner| is_range(view, *inner)),
        "call_expression" if callee(view, node) == Some("rev") => {
            receiver(view, node).is_some_and(|inner| is_range(view, inner))
        }
        _ => false,
    }
}

/// Whether `(0..n).find(|at| bytes[*at] == b'.')` keeps only places that hold an ASCII byte of `base`.
pub fn asks_each_place(view: &View, search: u32, on: u32, base: &str) -> bool {
    let Some((parameters, body)) = closure_of(view, search).filter(|_| is_range(view, on)) else {
        return false;
    };
    let [at] = names(view, parameters)[..] else {
        return false;
    };
    let reads = |index: &u32| {
        let [bytes, place] = view.children(*index)[..] else {
            return false;
        };
        view.kind(*index) == "index_expression"
            && view.text(place).trim_start_matches('*') == view.text(at)
            && is_bytes_of(view, bytes, base)
    };
    view.below(body)
        .filter(reads)
        .any(|index| ascii::tests(view, body, view.text(index)))
}

/// The width that `memchr(b'=', text.as_bytes())` finds in `base`.
pub fn searches_memory(view: &View, call: u32, base: &str) -> Option<usize> {
    let searches = matches!(callee(view, call), Some("memchr" | "memrchr"));
    let [byte, bytes] = arguments(view, call)[..] else {
        return None;
    };
    let written = view.text(byte);
    let known = searches && written.starts_with("b'") && is_bytes_of(view, bytes, base);
    ascii::width(written).filter(|_| known)
}

/// The width of `base[from..].find(..).map(|at| from + at)`.
pub fn rebased(view: &View, map: u32, search: u32, base: &str) -> Option<usize> {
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
