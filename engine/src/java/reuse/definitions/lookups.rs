//! Parameter signatures, entry points and name lookups for the definitions: a port of the Java half of
//! `languages/java/adapters/reuse/source/signature/jvm-signature.mts` and `definitions/definition-lookups.mts`.
use super::layout::{Layout, Range, angle_step};
use super::lexer::Token;
use std::collections::HashMap;

const TYPE_KEYWORDS: [&str; 5] = ["class", "interface", "enum", "record", "object"];
const DISCOVERED_BY: [&str; 4] = ["Extension", "Mojo", "Plugin", "AutoService"];
const ENTRY_MODIFIERS: [&str; 8] = [
    "public",
    "protected",
    "private",
    "static",
    "final",
    "abstract",
    "sealed",
    "open",
];

fn parameter_ranges(layout: &Layout, paren: usize, closing: usize) -> Vec<Range> {
    let mut ranges = Vec::new();
    let (mut from, mut depth) = (paren + 1, 0_i64);
    for index in layout.top_level(Range {
        from: paren + 1,
        to: closing,
    }) {
        depth += angle_step(layout.text(index));
        if layout.text(index) == "," && depth == 0 {
            ranges.push(Range { from, to: index });
            from = index + 1;
        }
    }
    ranges.push(Range { from, to: closing });
    ranges.retain(|range| range.to > range.from);
    ranges
}

fn parameter_start(layout: &Layout, from: usize) -> usize {
    let mut index = from;
    loop {
        let next = match layout.text(index) {
            "final" => index + 1,
            "@" => layout.annotations_end(index),
            _ => return index,
        };
        if next == index {
            return index;
        }
        index = next;
    }
}

/// The parameter types of a method, joined without spaces and separated by commas; empty for a type.
pub fn signature(layout: &Layout, paren: Option<usize>) -> String {
    let Some((paren, closing)) = paren.and_then(|paren| Some((paren, layout.closing(paren)?))) else {
        return String::new();
    };
    parameter_ranges(layout, paren, closing)
        .into_iter()
        .map(|range| {
            let start = parameter_start(layout, range.from);
            let end = range.to - 1;
            if start < end {
                layout.tokens[start..end]
                    .iter()
                    .map(|token| token.text.as_str())
                    .collect()
            } else {
                String::new()
            }
        })
        .collect::<Vec<String>>()
        .join(",")
}

/// The indexes of the tokens after the header that name each identifier.
pub fn name_positions(tokens: &[Token], header_end: usize) -> HashMap<&str, Vec<usize>> {
    let mut positions: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, token) in tokens.iter().enumerate().skip(header_end) {
        if token.kind == "identifier" {
            positions.entry(token.text.as_str()).or_default().push(index);
        }
    }
    positions
}

fn text(tokens: &[Token], index: usize) -> &str {
    tokens.get(index).map_or("", |token| token.text.as_str())
}

fn name_at(tokens: &[Token], at: usize) -> usize {
    let mut index = at + 1;
    while text(tokens, index + 1) == "." && index + 2 < tokens.len() {
        index += 2;
    }
    index
}

/// The index after an annotation, its arguments counted by parentheses alone.
fn annotation_end(tokens: &[Token], at: usize) -> usize {
    let mut index = name_at(tokens, at) + 1;
    if text(tokens, index) != "(" {
        return index;
    }
    let mut depth = 0_i64;
    while index < tokens.len() {
        depth += match text(tokens, index) {
            "(" => 1,
            ")" => -1,
            _ => 0,
        };
        if depth == 0 {
            return index + 1;
        }
        index += 1;
    }
    index
}

fn annotates_type(tokens: &[Token], at: usize) -> bool {
    let mut index = annotation_end(tokens, at);
    loop {
        match text(tokens, index) {
            "@" => index = annotation_end(tokens, index),
            modifier if ENTRY_MODIFIERS.contains(&modifier) => index += 1,
            other => return TYPE_KEYWORDS.contains(&other),
        }
    }
}

/// Whether a type carries an annotation by which a framework finds it (a plugin, an extension, a service).
pub fn has_discovery_annotation(tokens: &[Token], start: usize, end: usize) -> bool {
    (start..end).any(|index| {
        text(tokens, index) == "@"
            && DISCOVERED_BY.contains(&text(tokens, name_at(tokens, index)))
            && annotates_type(tokens, index)
    })
}

/// The names that follow a type keyword, in the order they first appear.
pub fn declared_types(tokens: &[Token]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let accessed = index
            .checked_sub(1)
            .is_some_and(|before| matches!(text(tokens, before), "." | "::"));
        let named = tokens.get(index + 1).filter(|next| next.kind == "identifier");
        if let Some(next) = named
            && TYPE_KEYWORDS.contains(&token.text.as_str())
            && !accessed
            && !found.contains(&next.text)
        {
            found.push(next.text.clone());
        }
    }
    found
}
