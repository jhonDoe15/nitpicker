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
const SIGNS: &[&str] = &["#", "::", "!", "for", "safe", "unsafe", "dyn", "impl", "where"];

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
        "dyn" | "impl" => return leading_lifetimes(tokens, at),
        "struct" => return unit_struct_bounds(tokens, at),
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

/// The lifetimes that stand before the first trait of a bound, each with its `+`: `dyn 'static + Send`.
fn leading_lifetimes(tokens: &Tokens, at: usize) -> Option<Mask> {
    let mut end = at + 1;
    while tokens.at(end).starts_with('\'') && tokens.at(end + 1) == "+" {
        end += 2;
    }
    (end > at + 1).then(|| blank(tokens, at + 1, end - 1))
}

/// The `where` clause of a unit struct, `struct A<T> where T: B;`.
fn unit_struct_bounds(tokens: &Tokens, at: usize) -> Option<Mask> {
    let mut first = at + 2;
    if tokens.at(first) == "<" {
        first = tokens.generics_end(first)? + 1;
    }
    if tokens.at(first) != "where" {
        return None;
    }
    let mut end = first + 1;
    loop {
        match tokens.at(end) {
            ";" => return Some(blank(tokens, first, end - 1)),
            "" | "{" => return None,
            "(" | "[" => end = tokens.partner(end)?,
            _ => {}
        }
        end += 1;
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

/// The last token of an attribute that stands where the grammar takes none: on a field of a struct pattern, on a
/// function parameter behind another attribute, on a later element of a tuple or on a closure's parameter.
fn attribute(tokens: &Tokens, at: usize) -> Option<usize> {
    let end = tokens.partner(at + 1);
    let first = first_attribute(tokens, at);
    let lead = tokens.before(first, 1);
    if starts_closure_parameter(tokens, first) {
        return end;
    }
    let open = tokens.around(at)?;
    let refused = match tokens.at(open) {
        "{" => patterns::is_struct_pattern(tokens, open),
        "(" if is_tuple(tokens, open) => lead == ",",
        "(" => tokens.before(at, 1) == "]" && is_parameter_list(tokens, open),
        _ => false,
    };
    end.filter(|_| refused)
}

/// The `#` of the first attribute of the run that the one at `at` belongs to.
fn first_attribute(tokens: &Tokens, at: usize) -> usize {
    let mut first = at;
    while let Some(before) = attribute_before(tokens, first) {
        first = before;
    }
    first
}

/// The `#` of an attribute that ends right before `at`.
fn attribute_before(tokens: &Tokens, at: usize) -> Option<usize> {
    let close = at.checked_sub(1).filter(|close| tokens.at(*close) == "]")?;
    let open = (0..close).rev().find(|open| tokens.partner(*open) == Some(close))?;
    open.checked_sub(1).filter(|hash| tokens.at(*hash) == "#")
}

/// Whether what stands at `at` begins a parameter of a closure: only parameters lie between it and the opening `|`,
/// and no value stands before that `|`, which would make it an operator.
fn starts_closure_parameter(tokens: &Tokens, at: usize) -> bool {
    if !matches!(tokens.before(at, 1), "|" | ",") {
        return false;
    }
    let parameter =
        |token: usize| tokens.is_word(token) || matches!(tokens.at(token), "," | ":" | "&" | "<" | ">" | "::");
    let bar = (0..at).rev().find(|token| !parameter(*token));
    bar.is_some_and(|bar| tokens.at(bar) == "|" && !follows_value(tokens, bar))
}

/// Whether a name or a closed group stands before `at`, so that what starts there belongs to it.
fn follows_value(tokens: &Tokens, at: usize) -> bool {
    let keyword = matches!(
        tokens.before(at, 1),
        "return" | "in" | "match" | "else" | "move" | "mut"
    );
    let named = at > 0 && tokens.is_word(at - 1) && !keyword;
    let closed = matches!(tokens.before(at, 1), ")" | ">" | "!" | "?");
    named || closed || tokens.before(at, 1) == "]" && attribute_before(tokens, at).is_none()
}

/// Whether a `(..)` group is a tuple of several elements, not the parameters or arguments behind a name.
fn is_tuple(tokens: &Tokens, open: usize) -> bool {
    if follows_value(tokens, open) {
        return false;
    }
    let close = tokens.partner(open).unwrap_or(open);
    let mut commas = (open + 1..close).filter(|at| tokens.at(*at) == ",");
    commas.any(|at| tokens.around(at) == Some(open))
}

fn is_parameter_list(tokens: &Tokens, open: usize) -> bool {
    let end = match tokens.before(open, 1) {
        ">" => tokens.generics_start(open - 1),
        _ => Some(open),
    };
    tokens.before(open, 1) == "fn" || end.is_some_and(|end| tokens.before(end, 2) == "fn")
}
