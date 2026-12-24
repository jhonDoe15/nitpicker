//! Every other place a file names a function: a use of it as a value, an import and the module a call goes through.
use crate::rust::rules::support::View;
use std::collections::BTreeSet;

/// The modules a path of this crate may name right before a function declared at `function`.
pub(super) fn homes(view: &View, function: u32) -> BTreeSet<String> {
    let mut parts = view.file.path.rsplit(['/', '\\']);
    let stem = parts.next().unwrap_or_default().trim_end_matches(".rs");
    let file = match stem {
        "mod" => parts.next().unwrap_or_default(),
        _ => stem,
    };
    let mut homes: BTreeSet<String> = ["crate", "self", "super", file].map(String::from).into();
    let mut at = view.parent(function);
    while let Some(holder) = at {
        if view.kind(holder) == "mod_item" {
            homes.extend(view.field(holder, "name").map(|name| view.text(name).to_string()));
        }
        at = view.parent(holder);
    }
    homes
}

/// The module written right before a name, if any: `b` of `a::b::name`.
pub(super) fn module<'f>(view: &View<'f>, path: u32) -> &'f str {
    view.text(path).rsplit("::").next().unwrap_or_default()
}

pub(super) enum Mention<'f> {
    /// A declaration or a call, which the rule reads elsewhere.
    Read,
    /// `use a::name;`, which says where the name comes from.
    Import(&'f str),
    /// Anything else: passed as a value, renamed, bound to a variable or written inside a macro. The name may then
    /// be called with a value the rule cannot see.
    Escapes,
}

pub(super) fn mention<'f>(view: &View<'f>, node: u32) -> Mention<'f> {
    let Some(holder) = view.parent(node) else {
        return Mention::Escapes;
    };
    let path = (view.kind(holder) == "scoped_identifier" && view.field(holder, "name") == Some(node))
        .then(|| view.field(holder, "path"))
        .flatten();
    let whole = if path.is_some() { holder } else { node };
    let Some(mut outer) = view.parent(whole) else {
        return Mention::Escapes;
    };
    if view.kind(outer) == "generic_function" {
        outer = view.parent(outer).unwrap_or(outer);
    }
    match view.kind(outer) {
        "function_item" | "function_signature_item" if view.field(outer, "name") == Some(whole) => Mention::Read,
        "call_expression" if view.children(outer).first() != view.children(outer).last() => {
            let called = view.field(outer, "function");
            let called = called.map(|called| view.field(called, "function").unwrap_or(called));
            if called == Some(whole) {
                Mention::Read
            } else {
                Mention::Escapes
            }
        }
        "use_declaration" => Mention::Import(path.map(|path| module(view, path)).unwrap_or_default()),
        "use_list" => {
            let listed = view.parent(outer).and_then(|list| view.field(list, "path"));
            let written = path.or(listed);
            Mention::Import(written.map(|path| module(view, path)).unwrap_or_default())
        }
        _ => Mention::Escapes,
    }
}
