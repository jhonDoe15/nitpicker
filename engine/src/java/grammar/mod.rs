//! The text tree-sitter parses in place of a Java file. Every change keeps each byte where it was, so the tree's
//! positions still point into the real text, and the rules read names from the real text.

pub mod catches;
mod code;
pub(crate) mod escapes;
mod java25;
pub mod literals;
pub mod names;
mod numbers;
mod whens;

use super::annotations_run::before_spread;
use code::Code;
use regex::Regex;
use std::sync::LazyLock;

/// The text with the two Java 25 forms masked too, for a file the grammar rejects otherwise. Only the design facts
/// read it: the rules of the other passes look for the constructor call and the imports these masks hide, so those
/// passes keep handing such a file back.
pub(crate) fn masked_java_25(text: &str) -> Option<String> {
    let older = masked(text);
    let text = older.as_deref().unwrap_or(text);
    let mut bytes = None;
    java25::mask(text, &Code::of(text), &mut bytes);
    String::from_utf8(bytes?).ok()
}

/// The grammar rejects an annotation between a type and `...`, and reads a record pattern with a qualified type
/// (`case Shape.Box(var inside) ->`, `value instanceof Shape.Box(var inside)`) as a method call. The first is blanked out; in the second the dots of the
/// record type become `_`, so the grammar sees one name and parses a record pattern. A pattern variable
/// named `when` is masked too (`whens`). The grammar also stops at a
/// NUL character, which Java allows in strings, text blocks, character literals and comments: there it becomes a
/// space. A NUL in code is left, so the file stays broken, as it is for PMD at the end of a file. The grammar rejects
/// a parenthesized assignment target (`(x) = 2`, `(this.f) += 1`): those parentheses become spaces, and the PMD tree
/// puts them back from the real text. Annotations after the `|` of a multi-catch become spaces too, and the backslash
/// of a Unicode escape in a name becomes a `_` (`names`); escaped comment delimiters and separators become plain
/// ones (`escapes`). A U+FFFD in code (a byte that is not UTF-8, as the JDK
/// decodes it) becomes three `_`, as Checkstyle accepts it in a name and the grammar does not.
pub fn masked(text: &str) -> Option<String> {
    let mut bytes: Option<Vec<u8>> = None;
    if text.contains("\\u") {
        escapes::mask_escaped_delimiters(text, &mut bytes);
    }
    let delimited = bytes.as_ref().and_then(|bytes| String::from_utf8(bytes.clone()).ok());
    let text = delimited.as_deref().unwrap_or(text);
    let code = &Code::of(text);
    if text.contains('\0') {
        blank_quoted_nul(text, code, &mut bytes);
    }
    if text.contains("catch") && text.contains('|') && text.contains('@') {
        catches::blank_alternative_annotations(text, code, &mut bytes);
    }
    if text.contains("\\u") {
        names::mask_escaped_names(text, code, &mut bytes);
        names::mask_multi_u_escapes_in_strings(text, code, &mut bytes);
    }
    if text.contains("...") {
        blank_spread_annotations(text, &mut bytes);
    }
    if text.contains("case") || text.contains("instanceof") {
        join_record_pattern_names(text, code, &mut bytes);
        if text.contains("when") {
            whens::mask_variables_named_when(text, code, &mut bytes);
        }
    }
    if text.contains(')') && text.contains('=') {
        blank_parenthesized_targets(text, code, &mut bytes);
    }
    if text.contains('\u{FFFD}') {
        mask_replacement_characters(text, code, &mut bytes);
    }
    if text.contains('_') {
        numbers::fill_number_underscores(text, code, &mut bytes);
    }
    if text.contains('0') {
        numbers::decimal_floats_after_zero(text, code, &mut bytes);
    }
    bytes.and_then(|bytes| String::from_utf8(bytes).ok())
}

fn mask_replacement_characters(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    let code = code.bytes();
    for (at, _) in text.match_indices('\u{FFFD}').filter(|(at, _)| code[*at]) {
        bytes.get_or_insert_with(|| text.as_bytes().to_vec())[at..at + 3].fill(b'_');
    }
}

fn blank_parenthesized_targets(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    static TARGET: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*(?:\[[^\[\]]*\])*$").expect("pattern"));
    static ASSIGNMENT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*(?:>>>=|<<=|>>=|[-+*/%&|^]=|=)").expect("pattern"));
    let raw = text.as_bytes();
    for (close, _) in text.match_indices(')') {
        let Some(sign) = ASSIGNMENT.find(&text[close + 1..]) else {
            continue;
        };
        if raw.get(close + 1 + sign.end()) == Some(&b'=') && sign.as_str().trim() == "=" {
            continue;
        }
        let code = code.bytes();
        if !code[close] {
            continue;
        }
        let mut depth = 0usize;
        let Some(open) = (0..=close).rev().filter(|at| code[*at]).find(|at| {
            match raw[*at] {
                b')' => depth += 1,
                b'(' => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0
        }) else {
            continue;
        };
        if !code[open..=close].iter().all(|inside| *inside) {
            continue;
        }
        let inner: String = text[open..=close]
            .chars()
            .filter(|character| !character.is_whitespace() && !matches!(character, '(' | ')'))
            .collect();
        if !TARGET.is_match(&inner) {
            continue;
        }
        let bytes = bytes.get_or_insert_with(|| text.as_bytes().to_vec());
        for at in open..=close {
            if matches!(raw[at], b'(' | b')') {
                bytes[at] = b' ';
            }
        }
    }
}

fn blank_spread_annotations(text: &str, bytes: &mut Option<Vec<u8>>) {
    let mut from = 0;
    while let Some(found) = text[from..].find('@') {
        let start = from + found;
        from = start + 1;
        let Some((_, dots)) = before_spread(text, start) else {
            continue;
        };
        let bytes = bytes.get_or_insert_with(|| text.as_bytes().to_vec());
        for byte in &mut bytes[start..dots] {
            if !byte.is_ascii_whitespace() {
                *byte = b' ';
            }
        }
        from = dots;
    }
}

fn blank_quoted_nul(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    let code = code.bytes();
    for (at, byte) in text.bytes().enumerate() {
        if byte == 0 && !code[at] {
            bytes.get_or_insert_with(|| text.as_bytes().to_vec())[at] = b' ';
        }
    }
}

static PATTERN_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:case|instanceof)\b").expect("pattern"));

fn join_record_pattern_names(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    let code = code.bytes();
    for case in PATTERN_START.find_iter(text).filter(|case| code[case.start()]) {
        let end = if case.as_str() == "case" {
            label_end(text, code, case.end())
        } else {
            pattern_end(text, code, case.end())
        };
        for name in record_names(&text[case.end()..end], &code[case.end()..end]) {
            let bytes = bytes.get_or_insert_with(|| text.as_bytes().to_vec());
            let written = &mut bytes[case.end() + name.start..case.end() + name.end];
            written
                .iter_mut()
                .filter(|byte| **byte == b'.')
                .for_each(|byte| *byte = b'_');
        }
    }
}

/// Where a label writes the dotted name of a record pattern.
fn record_names(label: &str, code: &[bool]) -> impl Iterator<Item = std::ops::Range<usize>> {
    static DOTTED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)+").expect("pattern"));
    let names = DOTTED.find_iter(label).map(|name| name.range());
    names.filter(|name| {
        code[name.clone()].iter().all(|inside| *inside)
            && opens_record_body(&label[name.end..])
            && !label[..name.start].ends_with(['.', '$'])
    })
}

/// Where the pattern after `instanceof` ends: after the parentheses of its record body, if it has one.
fn pattern_end(text: &str, code: &[bool], from: usize) -> usize {
    static RECORD_TYPE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)+\s*(?:<[^()]*>)?\s*\(").expect("pattern")
    });
    let bytes = text.as_bytes();
    let Some(head) = RECORD_TYPE.find(&text[from..]) else {
        return from;
    };
    let open = from + head.end() - 1;
    let mut depth = 0usize;
    for at in open..bytes.len() {
        if !code[at] {
            continue;
        }
        match bytes[at] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return at;
                }
            }
            b';' | b'{' | b'}' => return at,
            _ => {}
        }
    }
    bytes.len()
}

/// Where a case label ends: its `->` or `:`, or a `when` guard, outside parentheses.
fn label_end(text: &str, code: &[bool], from: usize) -> usize {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut at = from;
    while at < bytes.len() {
        if !code[at] {
            at += 1;
            continue;
        }
        match bytes[at] {
            b'(' => depth += 1,
            b')' if depth == 0 => return at,
            b')' => depth -= 1,
            b'{' | b'}' | b';' => return at,
            b'-' if depth == 0 && bytes.get(at + 1) == Some(&b'>') => return at,
            b':' if depth == 0 => return at,
            b'w' if depth == 0 && text[at..].starts_with("when") && word_edge(bytes, at, 4) => return at,
            _ => {}
        }
        at += 1;
    }
    at
}

fn word_edge(bytes: &[u8], at: usize, length: usize) -> bool {
    let word =
        |byte: Option<&u8>| byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_' || *byte == b'$');
    !word(at.checked_sub(1).and_then(|before| bytes.get(before))) && !word(bytes.get(at + length))
}

/// Whether a name is followed by `(`, perhaps after type arguments: the name is a record pattern's type.
fn opens_record_body(rest: &str) -> bool {
    let rest = rest.trim_start();
    let after = rest.strip_prefix('<').map_or(Some(rest), after_type_arguments);
    after.is_some_and(|after| after.trim_start().starts_with('('))
}

/// The text after the `>` that closes the type arguments `text` starts in.
fn after_type_arguments(text: &str) -> Option<&str> {
    let mut depth = 1usize;
    for (at, character) in text.char_indices() {
        match character {
            '<' => depth += 1,
            '>' if depth == 1 => return Some(&text[at + 1..]),
            '>' => depth -= 1,
            '(' | ')' | ';' => return None,
            _ => {}
        }
    }
    None
}
