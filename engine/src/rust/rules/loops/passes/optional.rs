//! Values that hold one element at most, an `Option` or a `Result`: a callback of theirs runs once, not in a loop.
use crate::rust::rules::support::{View, arguments, callee, declaration, holder_value, receiver};

/// Calls that pick one element or say that there is none.
const PICKS: &[&str] = &[
    "first",
    "last",
    "first_mut",
    "last_mut",
    "get",
    "get_mut",
    "find",
    "find_map",
    "next",
    "next_back",
    "nth",
    "peek",
    "pop",
    "pop_front",
    "pop_back",
    "max_by_key",
    "min_by_key",
    "max_by",
    "min_by",
    "reduce",
    "ok",
    "err",
    "position",
    "rposition",
    "strip_prefix",
    "strip_suffix",
    "split_once",
    "rsplit_once",
    "checked_sub",
    "checked_add",
];
/// Calls that give an `Option` or `Result` for one, and an iterator for an iterator.
const KEEPS: &[&str] = &[
    "cloned",
    "copied",
    "as_ref",
    "as_mut",
    "as_deref",
    "as_deref_mut",
    "clone",
    "take",
    "filter",
    "map",
    "map_err",
    "and_then",
    "or_else",
    "or",
    "xor",
    "zip",
    "flatten",
    "inspect",
    "ok_or",
    "ok_or_else",
];
const STEPS: usize = 40;

/// Whether a written type is an `Option` or a `Result`, behind references too.
fn optional_type(view: &View, written: u32) -> bool {
    let mut at = written;
    while view.kind(at) == "reference_type" {
        let Some(inner) = view.field(at, "type") else {
            return false;
        };
        at = inner;
    }
    let name = view
        .field(at, "type")
        .filter(|_| view.kind(at) == "generic_type")
        .unwrap_or(at);
    matches!(view.text(name).rsplit("::").next(), Some("Option" | "Result"))
}

/// The value a name was given, or whether its written type is optional.
enum Source {
    Written(bool),
    Value(u32),
    Unknown,
}

fn source(view: &View, name: u32) -> Source {
    let Some(holder) = declaration(view, name, view.text(name)) else {
        return Source::Unknown;
    };
    let whole = view.field(holder, "pattern").is_some_and(|pattern| {
        let kind = view.kind(pattern);
        kind == "identifier" || kind == "mut_pattern" || view.text(pattern) == view.text(name)
    });
    if !whole || !matches!(view.kind(holder), "let_declaration" | "parameter") {
        return Source::Unknown;
    }
    match view.field(holder, "type") {
        Some(written) => Source::Written(optional_type(view, written)),
        None => holder_value(view, holder).map_or(Source::Unknown, Source::Value),
    }
}

/// Whether every field of this name in the file is declared as optional.
fn optional_field(view: &View, access: u32) -> bool {
    let Some(name) = view.field(access, "field").map(|field| view.text(field)) else {
        return false;
    };
    let mut declared = view
        .all()
        .filter(|node| view.kind(*node) == "field_declaration")
        .filter(|field| view.field(*field, "name").is_some_and(|other| view.text(other) == name));
    let is_optional = |field: u32| {
        view.field(field, "type")
            .is_some_and(|written| optional_type(view, written))
    };
    declared.next().is_some_and(is_optional) && declared.all(is_optional)
}

/// Whether the function of the file that a call names returns an `Option` or a `Result`.
fn returns_optional(view: &View, call: u32) -> bool {
    let called = view
        .field(call, "function")
        .filter(|function| view.kind(*function) == "identifier");
    let Some(name) = called.map(|function| view.text(function)) else {
        return false;
    };
    let mut named = view.all().filter(|node| view.kind(*node) == "function_item");
    let item = named.find(|item| view.field(*item, "name").is_some_and(|other| view.text(other) == name));
    item.and_then(|item| view.field(item, "return_type"))
        .is_some_and(|written| optional_type(view, written))
}

/// Whether the value holds one element at most.
pub fn holds_one(view: &View, value: u32) -> bool {
    let mut at = value;
    for _ in 0..STEPS {
        match view.kind(at) {
            "reference_expression" | "parenthesized_expression" => match view.children(at).last() {
                Some(inner) => at = *inner,
                None => return false,
            },
            "identifier" => match source(view, at) {
                Source::Written(optional) => return optional,
                Source::Value(given) => at = given,
                Source::Unknown => return false,
            },
            "field_expression" => return optional_field(view, at),
            "call_expression" => {
                let Some(on) = receiver(view, at) else {
                    return returns_optional(view, at);
                };
                let name = callee(view, at).unwrap_or_default();
                if PICKS.contains(&name) {
                    return true;
                }
                if !KEEPS.contains(&name) || name == "take" && !arguments(view, at).is_empty() {
                    return false;
                }
                at = on;
            }
            _ => return false,
        }
    }
    false
}
