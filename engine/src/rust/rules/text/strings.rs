//! Which names and fields hold text: parameters, `let`s and struct fields typed `str`, `String` or `Cow<str>`, and
//! `let`s set from a string literal or a call that makes a `String`.
use crate::engine::source::{SourceFile, walk};
use crate::rust::rules::support::{bound, callee};
use std::collections::HashSet;
use tree_sitter::Node;

const MAKES_STRING: &[&str] = &["to_string", "to_owned", "to_lowercase", "to_uppercase", "to_ascii_lowercase", "to_ascii_uppercase", "trim", "trim_start", "trim_end", "as_str", "read_to_string", "replace", "replacen", "repeat"];

/// Whether a type is text: `str`, `String` or `Cow<str>`, behind any reference.
pub fn text_type(file: &SourceFile, kind: Node) -> bool {
    static NOISE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"&|'\w+|\bmut\b|\s|,").expect("regex"));
    let bare = NOISE.replace_all(file.text_of(kind), "");
    matches!(bare.as_ref(), "str" | "String" | "std::string::String" | "Cow<str>" | "std::borrow::Cow<str>" | "Box<str>" | "Rc<str>" | "Arc<str>")
}

fn makes_string(file: &SourceFile, value: Node) -> bool {
    match value.kind() {
        "string_literal" | "raw_string_literal" => true,
        "reference_expression" | "try_expression" => value.named_child(value.named_child_count().saturating_sub(1) as u32).is_some_and(|inner| makes_string(file, inner)),
        "macro_invocation" => value.child_by_field_name("macro").is_some_and(|name| file.text_of(name) == "format"),
        "call_expression" => {
            let function = value.child_by_field_name("function").map(|function| file.text_of(function)).unwrap_or_default();
            function.starts_with("String::") || callee(file, value).is_some_and(|name| MAKES_STRING.contains(&name))
        }
        _ => false,
    }
}

/// The text names a function's parameters and `let`s bind.
pub fn text_names(file: &SourceFile, function: Node) -> HashSet<String> {
    let mut names = HashSet::new();
    walk(function, |node| {
        let typed = match node.kind() {
            "parameter" | "let_declaration" => node.child_by_field_name("type").is_some_and(|kind| text_type(file, kind)),
            _ => false,
        };
        let made = node.kind() == "let_declaration" && node.child_by_field_name("type").is_none() && node.child_by_field_name("value").is_some_and(|value| makes_string(file, value));
        if typed || made {
            if let Some(pattern) = node.child_by_field_name("pattern") {
                names.extend(bound(file, pattern));
            }
        }
    });
    names
}

/// The struct fields of the file typed as text.
pub fn text_fields(file: &SourceFile) -> HashSet<String> {
    let mut names = HashSet::new();
    walk(file.tree.root_node(), |node| {
        if node.kind() == "field_declaration" && node.child_by_field_name("type").is_some_and(|kind| text_type(file, kind)) {
            if let Some(name) = node.child_by_field_name("name") {
                names.insert(file.text_of(name).to_string());
            }
        }
    });
    names
}
