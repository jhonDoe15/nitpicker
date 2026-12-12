//! `no-unchecked-byte-slice`: a string sliced by a range whose end is not known to be a char boundary.
use super::strings::{text_fields, text_names};
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, named_children, walk};
use crate::rust::rules::support::{Origin, callee, calls, in_test, origin, outer_function, receiver, report};
use tree_sitter::Node;

pub const ID: &str = "no-unchecked-byte-slice";
const FOUND_ON: &[&str] = &["find", "rfind", "char_indices", "match_indices", "rmatch_indices", "position", "rposition"];
const GUARDS: &[&str] = &["is_char_boundary", "floor_char_boundary", "ceil_char_boundary"];
const SHAPE_CHECKS: &[&str] = &["ends_with", "strip_suffix", "starts_with", "strip_prefix", "as_bytes", "bytes"];

pub struct UncheckedByteSlice;

fn unwrapped(node: Node) -> Node {
    let mut at = node;
    while at.kind() == "parenthesized_expression" {
        match at.named_child(0) {
            Some(inner) => at = inner,
            None => break,
        }
    }
    at
}

/// The string a receiver reads: `text` of `text`, `text[..end]`, `text.get(..end)?` or `text.as_str()`.
fn string_of<'f>(file: &'f SourceFile, searched: Node) -> &'f str {
    let mut at = searched;
    loop {
        let inner = match at.kind() {
            "try_expression" | "parenthesized_expression" | "reference_expression" => at.named_child(at.named_child_count().saturating_sub(1) as u32),
            "index_expression" => at.named_child(0),
            "call_expression" if matches!(callee(file, at), Some("get" | "as_str" | "as_bytes" | "trim_end" | "unwrap" | "expect")) => receiver(at),
            _ => None,
        };
        match inner {
            Some(inner) => at = inner,
            None => return file.text_of(at),
        }
    }
}

/// The strings the offset-giving calls in a value search.
fn found_on<'f>(file: &'f SourceFile, value: Node) -> Vec<&'f str> {
    calls(value).into_iter().filter(|call| callee(file, *call).is_some_and(|name| FOUND_ON.contains(&name))).filter_map(|call| receiver(call).map(|on| string_of(file, on))).collect()
}

/// The byte length of the ASCII text a `find` or `rfind` of the base looks for, when it is a literal.
fn found_width(file: &SourceFile, value: Node, base: &str) -> Option<usize> {
    let call = calls(value).into_iter().find(|call| matches!(callee(file, *call), Some("find" | "rfind")) && receiver(*call).is_some_and(|on| string_of(file, on) == base))?;
    let argument = call.child_by_field_name("arguments")?.named_child(0)?;
    let text = file.text_of(argument);
    let inner = text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).or_else(|| text.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')))?;
    (inner.is_ascii() && !inner.contains('\\')).then_some(inner.len())
}

/// Why an identifier used as an offset is not known to be a boundary of `base`.
fn name_reason(file: &SourceFile, name: Node, base: &str) -> Option<&'static str> {
    match origin(file, name, file.text_of(name)) {
        Origin::Parameter => Some("an offset passed in"),
        Origin::Value(value) => {
            let on = found_on(file, value);
            (!on.is_empty() && !on.contains(&base)).then_some("an offset taken from a different string")
        }
        Origin::Unknown => None,
    }
}

fn function_checks(file: &SourceFile, end: Node, base: &str, names: &[&str]) -> bool {
    outer_function(end).is_some_and(|function| calls(function).into_iter().any(|call| callee(file, call).is_some_and(|name| names.contains(&name)) && receiver(call).is_none_or(|on| file.text_of(on) == base)))
}

fn sum_reason(file: &SourceFile, end: Node, base: &str) -> Option<&'static str> {
    let (left, right) = (unwrapped(end.child_by_field_name("left")?), unwrapped(end.child_by_field_name("right")?));
    let operator = end.child_by_field_name("operator").map(|operator| file.text_of(operator))?;
    let right_is_length = right.kind() == "call_expression" && matches!(callee(file, right), Some("len" | "len_utf8"));
    match operator {
        "-" if left.kind() == "call_expression" && callee(file, left) == Some("len") && function_checks(file, end, base, SHAPE_CHECKS) => None,
        "-" => Some("an offset minus a count"),
        "+" if right_is_length => None,
        "+" => {
            let step = file.text_of(right).parse::<usize>().ok();
            let width = match left.kind() {
                "identifier" => match origin(file, left, file.text_of(left)) {
                    Origin::Value(value) => found_width(file, value, base),
                    _ => None,
                },
                _ => found_width(file, left, base),
            };
            if step.zip(width).is_some_and(|(step, width)| step <= width) { None } else { Some("an offset plus a count") }
        }
        _ => None,
    }
}

fn reason(file: &SourceFile, end: Node, base: &str) -> Option<&'static str> {
    let end = unwrapped(end);
    match end.kind() {
        "binary_expression" => sum_reason(file, end, base),
        "identifier" => name_reason(file, end, base),
        "field_expression" if end.child_by_field_name("field").is_some_and(|field| field.kind() == "field_identifier") => Some("an offset stored in a field"),
        _ => None,
    }
}

fn is_text(file: &SourceFile, base: Node, fields: &std::collections::HashSet<String>) -> bool {
    match base.kind() {
        "identifier" => outer_function(base).is_some_and(|function| text_names(file, function).contains(file.text_of(base))),
        "field_expression" => base.child_by_field_name("field").is_some_and(|field| fields.contains(file.text_of(field))),
        _ => false,
    }
}

fn check_slice(file: &SourceFile, index: Node, fields: &std::collections::HashSet<String>, out: &mut Vec<Finding>) {
    let parts = named_children(index);
    let (Some(base), Some(range)) = (parts.first().copied(), parts.get(1).copied()) else { return };
    if range.kind() != "range_expression" || !is_text(file, base, fields) || in_test(file, index) {
        return;
    }
    let base_text = file.text_of(base);
    if function_checks(file, index, base_text, GUARDS) {
        return;
    }
    let Some((end, why)) = named_children(range).into_iter().find_map(|end| reason(file, end, base_text).map(|why| (end, why))) else { return };
    let message = format!(
        "`{}` slices a string at `{}` ({why}), which is not known to be a char boundary: it panics on multi-byte text. Use `{base_text}.get(..)`, `char_indices` or `floor_char_boundary`.",
        file.text_of(index),
        file.text_of(end)
    );
    report(file, index, ID, message, out);
}

impl crate::engine::FileRule for UncheckedByteSlice {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let fields = text_fields(file);
        let mut slices = Vec::new();
        walk(file.tree.root_node(), |node| {
            if node.kind() == "index_expression" {
                slices.push(node);
            }
        });
        for index in slices {
            check_slice(file, index, &fields, out);
        }
    }
}
