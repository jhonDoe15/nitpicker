//! The names of a file whose value can't hold markup: plain strings, enum constants and constants.
use crate::java::review::source::{At, Source};
use crate::java::review::string_calls::names::Names;
use crate::java::tokens::Kind;
use rustc_hash::FxHashMap;

/// Whether a name is written in capitals, as constants are.
pub fn is_constant(name: &str) -> bool {
    let bytes = name.as_bytes();
    let capital = |byte: &u8| byte.is_ascii_uppercase() || byte.is_ascii_digit();
    bytes.len() >= 2
        && bytes[0].is_ascii_uppercase()
        && bytes.last().is_some_and(capital)
        && bytes.iter().all(|byte| capital(byte) || *byte == b'_')
}

fn is_no_type(text: &str) -> bool {
    matches!(
        text,
        "return" | "new" | "throw" | "else" | "case" | "yield" | "instanceof" | "in"
    )
}

fn declares(text: &str) -> bool {
    matches!(text, "val" | "var")
}

fn is_parameter(source: &Source, index: At) -> bool {
    let (before, next) = (source.text(index - 1), source.text(index + 1));
    if source.kotlin {
        next == ":" && matches!(before, "(" | ",")
    } else {
        source.is_name(index - 1) && !is_no_type(before) && matches!(next, "," | ")" | "->")
    }
}

/// The names in capitals that the file uses, unless one is a parameter.
pub fn constants<'a>(source: &Source<'a>) -> Names<'a> {
    let mut names = Names::default();
    let mut parameters = Names::default();
    for (index, token) in (0..).zip(&source.tokens) {
        if token.kind == Kind::Identifier && is_constant(token.text) {
            names.insert(token.text);
            if is_parameter(source, index) {
                parameters.insert(token.text);
            }
        }
        let used = token.template_names(source.kotlin);
        names.extend(used.into_iter().filter(|name| is_constant(name)));
    }
    names.retain(|name| !parameters.contains(name));
    names
}

/// Whether a value is a plain string and nothing else.
fn is_literal_at(source: &Source, at: At) -> bool {
    let plain = source
        .token(at)
        .is_some_and(|token| token.kind == Kind::String && token.template_names(source.kotlin).is_empty());
    let next = source.text(at + 1);
    let ends = if source.kotlin {
        at + 1 >= source.len() || source.line(at + 1) > source.line(at) || matches!(next, ";" | "}" | ")")
    } else {
        matches!(next, ";" | ",")
    };
    plain && ends
}

fn is_binding(source: &Source, index: At) -> bool {
    let (before, next) = (source.text(index - 1), source.text(index + 1));
    let ends = matches!(next, "," | ")" | ";" | ":" | "->");
    if source.kotlin {
        return declares(before) || ends;
    }
    let typed = (source.is_name(index - 1) && !is_no_type(before)) || matches!(before, ">" | "]");
    (typed && ends) || next == "->"
}

fn declared_value(source: &Source, index: At) -> Option<At> {
    if !source.kotlin || !declares(source.text(index - 1)) {
        return None;
    }
    if source.text(index + 1) == "=" {
        return Some(index + 2);
    }
    (source.text(index + 1) == ":" && source.text(index + 3) == "=").then_some(index + 4)
}

fn gives_literal(source: &Source, index: At) -> bool {
    if let Some(value) = declared_value(source, index) {
        return is_literal_at(source, value);
    }
    match source.text(index + 1) {
        "=" => is_literal_at(source, index + 2),
        "+=" => false,
        _ => !is_binding(source, index),
    }
}

/// The names that are only ever given plain strings.
pub fn literals<'a>(source: &Source<'a>) -> Names<'a> {
    let mut verdicts: FxHashMap<&str, bool> = FxHashMap::default();
    for index in (0..source.len()).filter(|index| source.is_name(*index)) {
        let assigns = matches!(source.text(index + 1), "=" | "+=");
        let member = source.text(index - 1) == "." && source.text(index - 2) != "this";
        if assigns || (!member && is_binding(source, index)) {
            let verdict = verdicts.entry(source.text(index)).or_insert(true);
            *verdict = *verdict && gives_literal(source, index);
        }
    }
    verdicts
        .into_iter()
        .filter_map(|(name, literal)| literal.then_some(name))
        .collect()
}

fn declared_type<'a>(source: &Source<'a>, index: At) -> &'a str {
    if !source.kotlin {
        source.text(index - 1)
    } else if source.text(index + 1) == ":" {
        source.text(index + 2)
    } else {
        ""
    }
}

/// The names whose type is an enum of the file, unless the file gives an enum another text.
pub fn enum_values<'a>(source: &Source<'a>) -> Names<'a> {
    let declared = |index: &At| source.text(*index) == "enum" && source.is_name(index + 1);
    let enums: Names = (0..source.len())
        .filter(declared)
        .map(|index| source.text(index + if source.kotlin { 2 } else { 1 }))
        .collect();
    let renamed = (0..source.len())
        .any(|index| source.text(index) == "toString" && matches!(source.text(index - 1), "String" | "fun"));
    let (mut names, mut others) = (Names::default(), Names::default());
    if renamed || enums.is_empty() {
        return names;
    }
    for index in (0..source.len()).filter(|index| source.is_name(*index) && is_binding(source, *index)) {
        let group = if enums.contains(declared_type(source, index)) {
            &mut names
        } else {
            &mut others
        };
        group.insert(source.text(index));
    }
    names.retain(|name| !others.contains(name));
    names
}
