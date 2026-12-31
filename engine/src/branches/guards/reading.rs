//! What a condition does besides giving a value.
use crate::near::tree::{Node, Tree, contains};
use crate::typescript::rules::logic_terms::purity::is_pure_method;

const ACCESSORS: [&str; 9] = [
    "size", "length", "count", "items", "keys", "values", "entries", "name", "id",
];
const READING_FUNCTIONS: [&str; 5] = ["len", "isinstance", "callable", "bool", "hasattr"];

/// Whether the value names a pattern of the language that the tree says no more about: `type_pattern:...`.
fn is_pattern(value: &str) -> bool {
    let is_word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    value
        .split_once(':')
        .is_some_and(|(kind, _)| kind.contains("pattern") && kind.bytes().all(is_word))
}

/// Whether one of the tests looks at the type of a value, which narrows it in the arm.
pub fn tests_type(labels: &[&Tree], condition: Option<&Tree>) -> bool {
    let narrows = |node: &Tree| node.is("type") || node.value.as_deref().is_some_and(is_pattern);
    let mut tests = labels.iter().copied().chain(condition);
    tests.any(|test| contains(test, &narrows, &|_| false))
}

/// `size`, `isEmpty` or `get_name`.
fn is_accessor(name: &str) -> bool {
    let rest = ["get", "is", "has", "can"]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix));
    let starts_word = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_';
    ACCESSORS.contains(&name) || rest.is_some_and(|rest| rest.bytes().next().is_none_or(starts_word))
}

fn only_reads(call: &Node) -> bool {
    let Some(callee) = call.children.first() else {
        return false;
    };
    if callee.is("name") {
        let name = callee.text.as_deref().or(callee.value.as_deref());
        return READING_FUNCTIONS.contains(&name.unwrap_or_default());
    }
    if !callee.is("member") {
        return false;
    }
    let receiver = callee.children.first().filter(|receiver| receiver.is("name"));
    let receiver = receiver.map(|receiver| receiver.value.as_deref().unwrap_or("undefined"));
    is_pure_method(receiver, callee.value.as_deref().unwrap_or("undefined"))
        || (call.children.len() == 1 && is_accessor(callee.value.as_deref().unwrap_or_default()))
}

fn is_reading(node: &Node) -> bool {
    match &*node.kind {
        "unary" => matches!(node.value.as_deref(), Some("!" | "-" | "+" | "~" | "not" | "typeof")),
        "call" => only_reads(node),
        kind => matches!(
            kind,
            "name" | "literal" | "this" | "member" | "index" | "binary" | "conditional"
        ),
    }
}

pub fn has_no_side_effects(condition: &Tree) -> bool {
    !contains(condition, &|node| !is_reading(node), &|_| false)
}
