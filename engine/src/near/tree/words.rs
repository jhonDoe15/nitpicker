//! The few words that kinds, bindings and literals of a tree are, kept once each.
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

const WORDS: [&str; 41] = [
    "name",
    "member",
    "call",
    "literal",
    "block",
    "evaluate",
    "declare",
    "type",
    "none",
    "return",
    "binary",
    "if",
    "assign",
    "new",
    "expression",
    "statement",
    "parameter",
    "parameters",
    "function",
    "lambda",
    "unary",
    "index",
    "conditional",
    "throw",
    "this",
    "foreach",
    "for",
    "while",
    "do",
    "break",
    "continue",
    "update",
    "bound",
    "free",
    "number",
    "string",
    "boolean",
    "null",
    "char",
    "enum",
    "undefined",
];
static OTHER_WORDS: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);

/// The text as one of the few words a node kind, literal or binding is.
pub fn word(text: &str) -> &'static str {
    if let Some(known) = WORDS.iter().find(|word| **word == text) {
        return known;
    }
    let mut others = OTHER_WORDS.lock().expect("the words");
    others.get(text).copied().unwrap_or_else(|| {
        let kept: &'static str = Box::leak(text.to_string().into_boxed_str());
        others.insert(kept);
        kept
    })
}
