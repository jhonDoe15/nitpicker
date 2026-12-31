//! A replacement built at run time that a regular expression reads as a template.
use super::names::{self, Names};
use crate::java::review::source::{At, MemberCall, Source, Span};
use crate::java::review::{Row, row};
use crate::java::tokens::{Kind, Token};
use regex::Regex;
use serde_json::json;
use std::sync::OnceLock;

const SCAN_AHEAD: At = 14;

struct Patterns {
    escape: Regex,
    matcher: Regex,
    template: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    let regex = |pattern: &str| Regex::new(pattern).expect("pattern");
    PATTERNS.get_or_init(|| Patterns {
        escape: regex("(?i)escape|quote"),
        matcher: regex("(?i)matcher"),
        template: regex(r"\$\{\s*([0-9A-Za-z_]+)\s*\}|\$([0-9A-Za-z_]+)"),
    })
}

fn is_type_or_constant(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_uppercase())
        && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn is_literal(source: &Source, target: Span) -> bool {
    source.slice(target).iter().all(|token| match token.kind {
        Kind::String => token.text.starts_with("\"\"\"") || source.string_value(*token).is_some(),
        Kind::Number => true,
        Kind::Identifier => is_type_or_constant(token.text),
        _ => matches!(token.text, "+" | "." | "(" | ")"),
    })
}

fn is_function(source: &Source, target: Span) -> bool {
    source.has_text(target, |text| matches!(text, "->" | "::" | "{" | "fun"))
}

/// Whether a value ends in a call that gives the name of an enum constant.
fn is_enum_text(source: &Source, target: Span) -> bool {
    if target.len() < 4 || source.text(target.to - 4) != "." || source.text(target.to - 2) != "(" {
        return false;
    }
    match source.text(target.to - 3) {
        "name" => true,
        "value" | "getValue" => source.tokens.iter().any(|token| token.text == "enum"),
        _ => false,
    }
}

fn is_plain(source: &Source, token: Token, numbers: &Names) -> bool {
    matches!(token.kind, Kind::Number | Kind::Char)
        || numbers.contains(token.text)
        || source.string_value(token).is_some()
}

fn is_numeric_template(source: &Source, target: Span, numbers: &Names) -> bool {
    source.only(target).is_some_and(|token| {
        token.kind == Kind::String
            && patterns().template.captures_iter(token.text).all(|found| {
                found
                    .get(1)
                    .or_else(|| found.get(2))
                    .is_some_and(|name| numbers.contains(name.as_str()))
            })
    })
}

/// Whether a value is a string with only numbers and plain strings put in.
fn is_numeric_format(source: &Source, target: Span, formats: &[MemberCall]) -> bool {
    let numbers = names::numeric(source);
    let call = formats
        .iter()
        .find(|call| call.close == target.to - 1 && call.dot >= target.from);
    let Some(call) = call else {
        return is_numeric_template(source, target, &numbers);
    };
    let first = usize::from(call.name == "format");
    call.arguments.iter().skip(first).all(|argument| {
        source
            .only(*argument)
            .is_some_and(|token| is_plain(source, token, &numbers))
    })
}

fn is_regex_declaration(source: &Source, index: At) -> bool {
    match source.text(index + 1) {
        ":" => source.text(index + 2) == "Regex",
        "=" => (index + 2..index + SCAN_AHEAD - 1)
            .any(|at| matches!(source.text(at), "Regex" | "toRegex") && source.text(at + 1) == "("),
        _ => false,
    }
}

fn regex_names<'a>(source: &Source<'a>) -> Names<'a> {
    (0..source.len())
        .filter(|index| is_regex_declaration(source, *index) && source.is_name(*index))
        .map(|index| source.text(index))
        .collect()
}

fn is_matcher(source: &Source, call: &MemberCall) -> bool {
    let before = call.dot - 1;
    if source.is_name(before) {
        return patterns().matcher.is_match(source.text(before));
    }
    let open = if source.text(before) == ")" {
        source.partner(before)
    } else {
        -1
    };
    open > 0 && source.text(open - 1) == "matcher"
}

fn java_target(source: &Source, call: &MemberCall) -> Option<Span> {
    let first_only = call.name == "replaceFirst";
    match call.arguments[..] {
        [_, replacement] if first_only || call.name == "replaceAll" => Some(replacement),
        [replacement] if !first_only && is_matcher(source, call) => Some(replacement),
        _ => None,
    }
}

fn kotlin_target(source: &Source, regexes: &Names, call: &MemberCall) -> Option<Span> {
    let [pattern, replacement] = call.arguments[..] else {
        return None;
    };
    if !matches!(call.name, "replace" | "replaceFirst") {
        return None;
    }
    let is_regex = source.text(pattern.from) == "Regex"
        || source.has_text(pattern, |text| text == "toRegex")
        || (pattern.len() == 1 && regexes.contains(source.text(pattern.from)));
    let on_regex = source.is_name(call.dot - 1) && regexes.contains(source.text(call.dot - 1));
    (is_regex || on_regex).then_some(replacement)
}

pub fn rows(display: &str, source: &Source) -> Vec<Row> {
    let calls = source.member_calls(&["replaceAll", "replaceFirst", "replace"]);
    if calls.is_empty() {
        return Vec::new();
    }
    let regexes = if source.kotlin {
        regex_names(source)
    } else {
        Names::default()
    };
    let formats = source.member_calls(&["format", "formatted"]);
    let found = calls.into_iter().filter_map(|call| {
        let target = if source.kotlin {
            kotlin_target(source, &regexes, &call)
        } else {
            java_target(source, &call)
        }?;
        let safe = is_literal(source, target)
            || is_function(source, target)
            || source.has_text(target, |text| patterns().escape.is_match(text))
            || is_enum_text(source, target)
            || is_numeric_format(source, target, &formats);
        let method = source.frame_at(call.open).map(|frame| source.frames[frame].name);
        (!safe).then(|| {
            row(
                display,
                source.line(call.open - 1),
                json!({ "name": source.joined(target), "call": call.name, "method": method }),
            )
        })
    });
    found.collect()
}
