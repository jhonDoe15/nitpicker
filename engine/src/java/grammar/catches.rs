use super::code::Code;
use crate::java::annotations_run::run_from;
use regex::Regex;
use std::sync::LazyLock;

/// The grammar rejects annotations on the alternatives after the `|` of a multi-catch
/// (`catch (A | @Nullable B e)`): they become spaces, and the checks read them from the real text.
pub(super) fn blank_alternative_annotations(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    static CATCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bcatch\b").expect("pattern"));
    for found in CATCH.find_iter(text) {
        if code.bytes()[found.start()] {
            blank_alternatives(text, code.bytes(), found.end(), bytes);
        }
    }
}

/// Blanks the annotations after each `|` between the parentheses of the `catch` that ends at `end`.
fn blank_alternatives(text: &str, code: &[bool], end: usize, bytes: &mut Option<Vec<u8>>) {
    let raw = text.as_bytes();
    // Whitespace and comments may stand between `catch` and its `(`.
    let open = (end..raw.len()).find(|&at| !raw[at].is_ascii_whitespace() && code[at]);
    let Some(open) = open.filter(|&at| raw[at] == b'(') else {
        return;
    };
    let mut depth = 1usize;
    for at in (open + 1..raw.len()).filter(|&at| code[at]) {
        match raw[at] {
            b'(' => depth += 1,
            b')' | b'{' | b'}' | b';' if depth == 1 => return,
            b')' => depth -= 1,
            b'|' if depth == 1 => blank_run(text, at + 1, bytes),
            _ => {}
        }
    }
}

fn blank_run(text: &str, from: usize, bytes: &mut Option<Vec<u8>>) {
    let (found, _) = run_from(text, from);
    let (Some(first), Some(last)) = (found.first(), found.last()) else {
        return;
    };
    let bytes = bytes.get_or_insert_with(|| text.as_bytes().to_vec());
    for byte in &mut bytes[first.start..last.end] {
        if !byte.is_ascii_whitespace() {
            *byte = b' ';
        }
    }
}

/// The annotations written after each `|` of a multi-catch type, which the grammar masks, with the type they
/// stand before.
pub fn alternative_annotations(
    text: &str,
    union: tree_sitter::Node,
) -> Vec<(Vec<crate::java::annotations_run::Written>, usize)> {
    let mut found = Vec::new();
    let mut cursor = union.walk();
    for part in union.children(&mut cursor) {
        if part.kind() == "|" {
            let (written, at) = run_from(text, part.end_byte());
            if !written.is_empty() {
                found.push((written, at));
            }
        }
    }
    found
}
