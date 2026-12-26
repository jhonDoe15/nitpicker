//! The text tree-sitter-rust parses when it cannot read a file as written. Every change keeps each byte where it was,
//! so the tree's positions still point into the real text, and the rules read names from the real text. What each
//! mask leaves out of the tree is listed in the engine's README.
mod lexer;
mod patterns;

#[cfg(test)]
mod tests;

use super::calls::sites::PRIMITIVES;
use lexer::Tokens;
use std::ops::Range;

/// What every mask starts from: without one of these there is nothing to change.
const SIGNS: &[&str] = &["#", "::", "!", "for", "safe", "unsafe"];

/// The text with the constructs masked that are valid Rust and that the grammar rejects, or `None` when it has none.
pub fn masked(text: &str) -> Option<String> {
    if !SIGNS.iter().any(|sign| text.contains(sign)) {
        return None;
    }
    let tokens = Tokens::of(text)?;
    let masks: Vec<Mask> = (0..tokens.len()).filter_map(|at| mask(&tokens, at)).collect();
    if masks.is_empty() {
        return None;
    }
    let mut bytes = text.as_bytes().to_vec();
    for Mask { bytes: range, with } in masks {
        bytes[range]
            .iter_mut()
            .filter(|byte| !byte.is_ascii_whitespace())
            .for_each(|byte| *byte = with);
    }
    String::from_utf8(bytes).ok()
}

struct Mask {
    bytes: Range<usize>,
    with: u8,
}

fn mask(tokens: &Tokens, at: usize) -> Option<Mask> {
    let next = tokens.at(at + 1);
    let last = match tokens.at(at) {
        "#" if next == "[" => attribute(tokens, at),
        "{" if patterns::is_struct_pattern(tokens, at) => {
            return patterns::turbofish(tokens, at).map(|(first, last)| blank(tokens, first, last));
        }
        "for" if next == "<" && tokens.before(at, 1) == "+" => tokens.generics_end(at + 1),
        "safe" if matches!(next, "fn" | "static") && is_foreign(tokens, at) => Some(at),
        "unsafe" if next == "static" && is_foreign(tokens, at) => Some(at),
        name if PRIMITIVES.contains(&name) && names_no_type(tokens, at) => {
            let end = tokens.bytes(at, at).end;
            return Some(Mask {
                bytes: end - 1..end,
                with: b'_',
            });
        }
        _ => None,
    };
    last.map(|last| blank(tokens, at, last))
}

fn blank(tokens: &Tokens, first: usize, last: usize) -> Mask {
    Mask {
        bytes: tokens.bytes(first, last),
        with: b' ',
    }
}

/// Whether the name of a primitive type is that of a function with a turbofish or of a macro.
fn names_no_type(tokens: &Tokens, at: usize) -> bool {
    match tokens.at(at + 1) {
        "::" => tokens.at(at + 2) == "<",
        "!" => matches!(tokens.at(at + 2), "(" | "[" | "{"),
        _ => false,
    }
}

/// Whether a token stands directly in the body of an `extern` block.
fn is_foreign(tokens: &Tokens, at: usize) -> bool {
    let body = tokens.around(at).filter(|open| tokens.at(*open) == "{");
    body.is_some_and(|open| tokens.before(open, 1) == "extern" || tokens.before(open, 2) == "extern")
}

/// The last token of an attribute that stands where the grammar takes none: on a field of a struct pattern, or on a
/// function parameter behind another attribute.
fn attribute(tokens: &Tokens, at: usize) -> Option<usize> {
    let open = tokens.around(at)?;
    let refused = match tokens.at(open) {
        "{" => patterns::is_struct_pattern(tokens, open),
        "(" => tokens.before(at, 1) == "]" && is_parameter_list(tokens, open),
        _ => false,
    };
    refused.then(|| tokens.partner(at + 1)).flatten()
}

fn is_parameter_list(tokens: &Tokens, open: usize) -> bool {
    let end = match tokens.before(open, 1) {
        ">" => tokens.generics_start(open - 1),
        _ => Some(open),
    };
    tokens.before(open, 1) == "fn" || end.is_some_and(|end| tokens.before(end, 2) == "fn")
}
