//! Which names and fields hold text: parameters, `let`s and struct fields typed `str`, `String` or `Cow<str>`, and
//! `let`s set from a string literal or a call that makes a `String`.
use crate::rust::rules::support::{View, bound, callee};
use std::collections::HashSet;

const MAKES_STRING: &[&str] = &[
    "to_string",
    "to_owned",
    "to_lowercase",
    "to_uppercase",
    "to_ascii_lowercase",
    "to_ascii_uppercase",
    "trim",
    "trim_start",
    "trim_end",
    "as_str",
    "read_to_string",
    "replace",
    "replacen",
    "repeat",
];

/// Whether a type is text: `str`, `String` or `Cow<str>`, behind any reference.
pub fn text_type(view: &View, kind: u32) -> bool {
    static NOISE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"&|'\w+|\bmut\b|\s|,").expect("regex"));
    let bare = NOISE.replace_all(view.text(kind), "");
    matches!(
        bare.as_ref(),
        "str"
            | "String"
            | "std::string::String"
            | "Cow<str>"
            | "std::borrow::Cow<str>"
            | "Box<str>"
            | "Rc<str>"
            | "Arc<str>"
    )
}

fn makes_string(view: &View, value: u32) -> bool {
    match view.kind(value) {
        "string_literal" | "raw_string_literal" => true,
        "reference_expression" | "try_expression" => view
            .children(value)
            .last()
            .is_some_and(|inner| makes_string(view, *inner)),
        "macro_invocation" => view
            .field(value, "macro")
            .is_some_and(|name| view.text(name) == "format"),
        "call_expression" => {
            let function = view
                .field(value, "function")
                .map(|function| view.text(function))
                .unwrap_or_default();
            function.starts_with("String::") || callee(view, value).is_some_and(|name| MAKES_STRING.contains(&name))
        }
        _ => false,
    }
}

/// The text names a function's parameters and `let`s bind.
pub fn text_names(view: &View, function: u32) -> HashSet<String> {
    let mut names = HashSet::new();
    for node in view.below(function) {
        let typed = matches!(view.kind(node), "parameter" | "let_declaration")
            && view.field(node, "type").is_some_and(|kind| text_type(view, kind));
        let made = view.kind(node) == "let_declaration"
            && view.field(node, "type").is_none()
            && view.field(node, "value").is_some_and(|value| makes_string(view, value));
        if typed || made {
            if let Some(pattern) = view.field(node, "pattern") {
                names.extend(bound(view, pattern));
            }
        }
    }
    names
}

/// The struct fields of the file typed as text.
pub fn text_fields(view: &View) -> HashSet<String> {
    let typed = |node: &u32| {
        view.kind(*node) == "field_declaration" && view.field(*node, "type").is_some_and(|kind| text_type(view, kind))
    };
    view.all()
        .filter(typed)
        .filter_map(|node| view.field(node, "name"))
        .map(|name| view.text(name).to_string())
        .collect()
}
