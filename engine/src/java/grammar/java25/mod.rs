//! The two forms of Java 25 the grammar does not have. A module import becomes blanks. A `super(..)` or `this(..)`
//! call with statements before it (a flexible constructor body) gets a `_` as its first byte, so the grammar reads a
//! method call, which is what javac's tree holds; the facts still read the real name from the text.

use super::Code;
use regex::Regex;
use std::sync::LazyLock;

pub(super) fn mask(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    if text.contains("module") {
        blank_module_imports(text, code, bytes);
    }
    mask_late_constructor_calls(text, code, bytes);
}

fn blank_module_imports(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\bimport(?:\s|/\*(?s:.*?)\*/)+module\s+[A-Za-z_$][\w$]*(?:\s*\.\s*[A-Za-z_$][\w$]*)*\s*;")
            .expect("pattern")
    });
    for import in IMPORT.find_iter(text) {
        if !code.bytes()[import.start()] {
            continue;
        }
        let bytes = bytes.get_or_insert_with(|| text.as_bytes().to_vec());
        for byte in &mut bytes[import.range()] {
            if !byte.is_ascii_whitespace() {
                *byte = b' ';
            }
        }
    }
}

/// A call that follows `;` or `}` is not the first thing in its body, where the grammar expects it.
fn mask_late_constructor_calls(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    static CALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:super|this)\s*\(").expect("pattern"));
    for call in CALL.find_iter(text) {
        let code = code.bytes();
        if !code[call.start()] {
            continue;
        }
        let mut before = text.as_bytes()[..call.start()]
            .iter()
            .enumerate()
            .rev()
            .filter(|(at, byte)| code[*at] && !byte.is_ascii_whitespace())
            .map(|(_, byte)| *byte);
        let mut last = before.next();
        if last == Some(b'.') {
            last = before.find(|byte| !(byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'.')));
        }
        if matches!(last, Some(b';' | b'}')) {
            bytes.get_or_insert_with(|| text.as_bytes().to_vec())[call.start()] = b'_';
        }
    }
}
