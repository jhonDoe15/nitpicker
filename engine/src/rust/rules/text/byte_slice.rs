//! `no-unchecked-byte-slice`: a string sliced by a range whose end is not known to be a char boundary.
use super::boundary;
use super::strings::{text_fields, text_names, text_type};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{Origin, View, callee, calls, declaration, in_test, origin, outer_function, receiver, report};
use std::collections::{HashMap, HashSet};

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

fn function_checks(view: &View, end: u32, base: &str, names: &[&str]) -> bool {
    outer_function(view, end).is_some_and(|function| calls(view, function).into_iter().any(|call| callee(view, call).is_some_and(|name| names.contains(&name)) && receiver(view, call).is_none_or(|on| view.text(on) == base)))
}

fn sum_reason(view: &View, end: u32, base: &str) -> Option<&'static str> {
    let (left, right) = (unwrapped(view, view.field(end, "left")?), unwrapped(view, view.field(end, "right")?));
    let right_is_length = view.kind(right) == "call_expression" && matches!(callee(view, right), Some("len" | "len_utf8"));
    match view.marks(end) {
        "-" if view.kind(left) == "call_expression" && callee(view, left) == Some("len") && function_checks(view, end, base, SHAPE_CHECKS) => None,
        "-" if view.kind(left) == "call_expression"
            && callee(view, left) == Some("len")
            && receiver(view, left).is_some_and(|on| view.text(on) == base)
            && boundary::leads_back(view, end, right, base) =>
        {
            None
        }
        "-" => Some("an offset minus a count"),
        "+" if right_is_length || boundary::offset_within(view, left, right, base) || boundary::leads_on(view, left, right, base) => None,
        "+" => {
            let step = view.text(right).parse::<usize>().ok();
            let width = boundary::width(view, left, base);
            let within = step.zip(width).is_some_and(|(step, width)| step <= width);
            (!within).then_some("an offset plus a count")
        }
        _ => None,
    }
}

/// An offset that is not known to be a boundary: in the slice itself, or in a call that hands it to the function that
/// slices.
#[derive(Clone, Copy)]
struct Doubt {
    at: u32,
    offset: u32,
    why: &'static str,
}

/// The offsets in doubt of the parameters of the file's private functions, by where the parameter is declared and the
/// string it cuts. A parameter that is being judged has none, so a function that calls itself is judged by the others.
#[derive(Default)]
struct Judged(HashMap<(u32, String), Vec<Doubt>>);

impl Judged {
    fn doubts(&mut self, view: &View, at: u32, offset: u32, base: &str) -> Vec<Doubt> {
        let offset = unwrapped(view, offset);
        if function_checks(view, at, base, GUARDS) || boundary::guarded(view, at, offset, base) {
            return Vec::new();
        }
        let why = match view.kind(offset) {
            "binary_expression" => sum_reason(view, offset, base),
            "identifier" => return self.of_name(view, at, offset, base),
            "field_expression" if view.field(offset, "field").is_some_and(|field| view.kind(field) == "field_identifier") => Some("an offset stored in a field"),
            _ => None,
        };
        why.map(|why| Doubt { at, offset, why }).into_iter().collect()
    }

    fn of_name(&mut self, view: &View, at: u32, name: u32, base: &str) -> Vec<Doubt> {
        let why = match origin(view, name, view.text(name)) {
            Origin::Parameter => return self.of_parameter(view, at, name, base),
            Origin::Value(_) if boundary::of_name(view, name, base).is_some() => None,
            Origin::Value(value) => {
                let on = found_on(view, value);
                (!on.is_empty() && !on.contains(&base)).then_some("an offset taken from a different string")
            }
            Origin::Unknown => None,
        };
        why.map(|why| Doubt { at, offset: name, why }).into_iter().collect()
    }

    fn of_parameter(&mut self, view: &View, at: u32, name: u32, base: &str) -> Vec<Doubt> {
        let Some(holder) = declaration(view, name, view.text(name)) else { return Vec::new() };
        let key = (holder, format!("{} {base}", view.text(name)));
        if let Some(known) = self.0.get(&key) {
            return known.clone();
        }
        let Some(calls) = boundary::passed(view, name, view.text(name), base) else {
            return vec![Doubt { at, offset: name, why: "an offset passed in" }];
        };
        self.0.insert(key.clone(), Vec::new());
        let found: Vec<Doubt> = calls.iter().flat_map(|call| self.doubts(view, call.call, call.offset, call.base)).collect();
        self.0.insert(key, found.clone());
        found
    }
}

/// Whether the binding a name reads holds something else than text, whatever other bindings of that name hold.
fn holds_other(view: &View, base: u32) -> bool {
    let Some(holder) = declaration(view, base, view.text(base)) else { return false };
    if let Some(kind) = view.field(holder, "type").filter(|_| matches!(view.kind(holder), "let_declaration" | "parameter")) {
        return view.text(kind) != "_" && !text_type(view, kind);
    }
    let value = boundary::bound_value(view, base, view.text(base)).filter(|_| view.kind(holder) == "let_declaration");
    value.is_some_and(|value| match view.kind(value) {
        "array_expression" => true,
        "macro_invocation" => view.field(value, "macro").is_some_and(|name| view.text(name) == "vec"),
        "call_expression" => {
            let function = view.field(value, "function").map(|function| view.text(function)).unwrap_or_default();
            callee(view, value) == Some("as_bytes") || function.contains("collect::<Vec<")
        }
        _ => false,
    })
}

fn is_text(view: &View, base: u32, fields: &HashSet<String>) -> bool {
    match view.kind(base) {
        "identifier" => {
            let named = outer_function(view, base)
                .is_some_and(|function| text_names(view, function).contains(view.text(base)));
            named && !holds_other(view, base)
        }
        "field_expression" => view.field(base, "field").is_some_and(|field| fields.contains(view.text(field))),
        _ => false,
    }
}

fn message(view: &View, slice: u32, base: &str, doubt: Doubt) -> String {
    let (at, offset, why) = (view.text(doubt.at), view.text(doubt.offset), doubt.why);
    if doubt.at == slice {
        return format!(
            "`{at}` slices a string at `{offset}` ({why}), which is not known to be a char boundary: it panics on multi-byte text. Use `{base}.get(..)`, `char_indices` or `floor_char_boundary`."
        );
    }
    format!(
        "`{at}` passes `{offset}` ({why}) to a function that slices a string there, in `{}`. It is not known to be a char boundary: it panics on multi-byte text. Take it from `char_indices`, or cut with `get(..)`.",
        view.text(slice)
    )
}

fn check_slice(view: &View, index: u32, fields: &HashSet<String>, judged: &mut Judged) -> Vec<(u32, String)> {
    let parts = view.children(index);
    let (Some(base), Some(range)) = (parts.first().copied(), parts.get(1).copied()) else { return Vec::new() };
    if view.kind(range) != "range_expression" || !is_text(view, base, fields) || in_test(view, index) {
        return Vec::new();
    }
    let base = view.text(base);
    let found: Vec<Doubt> = view.children(range).iter().flat_map(|end| judged.doubts(view, index, *end, base)).collect();
    let own = found.iter().find(|doubt| doubt.at == index);
    let calls = found.iter().filter(|doubt| doubt.at != index);
    own.into_iter().chain(calls).map(|doubt| (doubt.at, message(view, index, base, *doubt))).collect()
}

impl crate::engine::FileRule for UncheckedByteSlice {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let fields = text_fields(&view);
        let (mut judged, mut reported) = (Judged::default(), HashSet::new());
        for index in view.all().filter(|node| view.kind(*node) == "index_expression") {
            for (node, message) in check_slice(&view, index, &fields, &mut judged) {
                if reported.insert(node) {
                    report(&view, node, ID, message, out);
                }
            }
        }
    }
}
