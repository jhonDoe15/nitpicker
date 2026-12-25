//! `no-unchecked-byte-slice`: a string sliced by a range whose end is not known to be a char boundary.
use super::boundary;
use super::judged::{Doubt, Judged};
use super::strings::{text_fields, text_names, text_type};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, callee, declaration, in_test, outer_function, report};
use std::collections::HashSet;

pub const ID: &str = "no-unchecked-byte-slice";

pub struct UncheckedByteSlice;

/// Whether the binding a name reads holds something else than text, whatever other bindings of that name hold.
fn holds_other(view: &View, base: u32) -> bool {
    let Some(holder) = declaration(view, base, view.text(base)) else {
        return false;
    };
    if let Some(kind) = view
        .field(holder, "type")
        .filter(|_| matches!(view.kind(holder), "let_declaration" | "parameter"))
    {
        return view.text(kind) != "_" && !text_type(view, kind);
    }
    let value = boundary::bound_value(view, base, view.text(base)).filter(|_| view.kind(holder) == "let_declaration");
    value.is_some_and(|value| match view.kind(value) {
        "array_expression" => true,
        "macro_invocation" => view.field(value, "macro").is_some_and(|name| view.text(name) == "vec"),
        "call_expression" => {
            let function = view
                .field(value, "function")
                .map(|function| view.text(function))
                .unwrap_or_default();
            callee(view, value) == Some("as_bytes") || function.contains("collect::<Vec<")
        }
        _ => false,
    })
}

fn is_text(view: &View, base: u32, fields: &HashSet<String>) -> bool {
    match view.kind(base) {
        "identifier" => {
            let named =
                outer_function(view, base).is_some_and(|function| text_names(view, function).contains(view.text(base)));
            named && !holds_other(view, base)
        }
        "field_expression" => view
            .field(base, "field")
            .is_some_and(|field| fields.contains(view.text(field))),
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

fn check_slice<'f>(
    view: &View<'f>,
    index: u32,
    fields: &HashSet<String>,
    judged: &mut Judged<'_, 'f>,
) -> Vec<(u32, String)> {
    let parts = view.children(index);
    let (Some(base), Some(range)) = (parts.first().copied(), parts.get(1).copied()) else {
        return Vec::new();
    };
    if view.kind(range) != "range_expression" || !is_text(view, base, fields) || in_test(view, index) {
        return Vec::new();
    }
    let base = view.text(base);
    let found: Vec<Doubt> = view
        .children(range)
        .iter()
        .flat_map(|end| judged.doubts(index, *end, base))
        .collect();
    let own = found.iter().find(|doubt| doubt.at == index);
    let calls = found.iter().filter(|doubt| doubt.at != index);
    own.into_iter()
        .chain(calls)
        .map(|doubt| (doubt.at, message(view, index, base, *doubt)))
        .collect()
}

impl crate::engine::FileRule for UncheckedByteSlice {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let fields = text_fields(&view);
        let (mut judged, mut reported) = (Judged::of(&view), HashSet::new());
        for index in view.all().filter(|node| view.kind(*node) == "index_expression") {
            for (node, message) in check_slice(&view, index, &fields, &mut judged) {
                if reported.insert(node) {
                    report(&view, node, ID, message, out);
                }
            }
        }
    }
}
