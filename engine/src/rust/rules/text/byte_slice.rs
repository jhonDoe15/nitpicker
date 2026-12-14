//! `no-unchecked-byte-slice`: a string sliced by a range whose end is not known to be a char boundary.
use super::strings::{text_fields, text_names};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{Origin, View, arguments, callee, calls, in_test, origin, outer_function, receiver, report};
use std::collections::HashSet;

pub const ID: &str = "no-unchecked-byte-slice";
const FOUND_ON: &[&str] = &["find", "rfind", "char_indices", "match_indices", "rmatch_indices", "position", "rposition"];
const GUARDS: &[&str] = &["is_char_boundary", "floor_char_boundary", "ceil_char_boundary"];
const SHAPE_CHECKS: &[&str] = &["ends_with", "strip_suffix", "starts_with", "strip_prefix", "as_bytes", "bytes"];

pub struct UncheckedByteSlice;

fn unwrapped(view: &View, node: u32) -> u32 {
    let mut at = node;
    while view.kind(at) == "parenthesized_expression" {
        match view.children(at).first() {
            Some(inner) => at = *inner,
            None => break,
        }
    }
    at
}

/// The string a receiver reads: `text` of `text`, `text[..end]`, `text.get(..end)?` or `text.as_str()`.
fn string_of<'f>(view: &View<'f>, searched: u32) -> &'f str {
    let mut at = searched;
    loop {
        let inner = match view.kind(at) {
            "try_expression" | "parenthesized_expression" | "reference_expression" => view.children(at).last().copied(),
            "index_expression" => view.children(at).first().copied(),
            "call_expression" if matches!(callee(view, at), Some("get" | "as_str" | "as_bytes" | "trim_end" | "unwrap" | "expect")) => receiver(view, at),
            _ => None,
        };
        match inner {
            Some(inner) => at = inner,
            None => return view.text(at),
        }
    }
}

/// The strings the offset-giving calls in a value search.
fn found_on<'f>(view: &View<'f>, value: u32) -> Vec<&'f str> {
    calls(view, value).into_iter().filter(|call| callee(view, *call).is_some_and(|name| FOUND_ON.contains(&name))).filter_map(|call| receiver(view, call).map(|on| string_of(view, on))).collect()
}

/// The byte length of the ASCII text a `find` or `rfind` of the base looks for, when it is a literal.
fn found_width(view: &View, value: u32, base: &str) -> Option<usize> {
    let call = calls(view, value).into_iter().find(|call| matches!(callee(view, *call), Some("find" | "rfind")) && receiver(view, *call).is_some_and(|on| string_of(view, on) == base))?;
    let argument = *arguments(view, call).first()?;
    let text = view.text(argument);
    let inner = text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).or_else(|| text.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')))?;
    (inner.is_ascii() && !inner.contains('\\')).then_some(inner.len())
}

/// Why an identifier used as an offset is not known to be a boundary of `base`.
fn name_reason(view: &View, name: u32, base: &str) -> Option<&'static str> {
    match origin(view, name, view.text(name)) {
        Origin::Parameter => Some("an offset passed in"),
        Origin::Value(value) => {
            let on = found_on(view, value);
            (!on.is_empty() && !on.contains(&base)).then_some("an offset taken from a different string")
        }
        Origin::Unknown => None,
    }
}

fn function_checks(view: &View, end: u32, base: &str, names: &[&str]) -> bool {
    outer_function(view, end).is_some_and(|function| calls(view, function).into_iter().any(|call| callee(view, call).is_some_and(|name| names.contains(&name)) && receiver(view, call).is_none_or(|on| view.text(on) == base)))
}

fn sum_reason(view: &View, end: u32, base: &str) -> Option<&'static str> {
    let (left, right) = (unwrapped(view, view.field(end, "left")?), unwrapped(view, view.field(end, "right")?));
    let right_is_length = view.kind(right) == "call_expression" && matches!(callee(view, right), Some("len" | "len_utf8"));
    match view.marks(end) {
        "-" if view.kind(left) == "call_expression" && callee(view, left) == Some("len") && function_checks(view, end, base, SHAPE_CHECKS) => None,
        "-" => Some("an offset minus a count"),
        "+" if right_is_length => None,
        "+" => {
            let step = view.text(right).parse::<usize>().ok();
            let width = match view.kind(left) {
                "identifier" => match origin(view, left, view.text(left)) {
                    Origin::Value(value) => found_width(view, value, base),
                    _ => None,
                },
                _ => found_width(view, left, base),
            };
            if step.zip(width).is_some_and(|(step, width)| step <= width) { None } else { Some("an offset plus a count") }
        }
        _ => None,
    }
}

fn reason(view: &View, end: u32, base: &str) -> Option<&'static str> {
    let end = unwrapped(view, end);
    match view.kind(end) {
        "binary_expression" => sum_reason(view, end, base),
        "identifier" => name_reason(view, end, base),
        "field_expression" if view.field(end, "field").is_some_and(|field| view.kind(field) == "field_identifier") => Some("an offset stored in a field"),
        _ => None,
    }
}

fn is_text(view: &View, base: u32, fields: &HashSet<String>) -> bool {
    match view.kind(base) {
        "identifier" => outer_function(view, base).is_some_and(|function| text_names(view, function).contains(view.text(base))),
        "field_expression" => view.field(base, "field").is_some_and(|field| fields.contains(view.text(field))),
        _ => false,
    }
}

fn check_slice(view: &View, index: u32, fields: &HashSet<String>, out: &mut Vec<Finding>) {
    let parts = view.children(index);
    let (Some(base), Some(range)) = (parts.first().copied(), parts.get(1).copied()) else { return };
    if view.kind(range) != "range_expression" || !is_text(view, base, fields) || in_test(view, index) {
        return;
    }
    let base_text = view.text(base);
    if function_checks(view, index, base_text, GUARDS) {
        return;
    }
    let Some((end, why)) = view.children(range).iter().find_map(|end| reason(view, *end, base_text).map(|why| (*end, why))) else { return };
    let message = format!(
        "`{}` slices a string at `{}` ({why}), which is not known to be a char boundary: it panics on multi-byte text. Use `{base_text}.get(..)`, `char_indices` or `floor_char_boundary`.",
        view.text(index),
        view.text(end)
    );
    report(view, index, ID, message, out);
}

impl crate::engine::FileRule for UncheckedByteSlice {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let fields = text_fields(&view);
        for index in view.all().filter(|node| view.kind(*node) == "index_expression") {
            check_slice(&view, index, &fields, out);
        }
    }
}
