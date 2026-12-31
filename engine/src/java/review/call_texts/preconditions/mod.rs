//! `PreconditionMessageNamesOtherValue`: a check whose message names another value than the one it checks.
mod scopes;

use super::calls::{Call, literal_text, short};
use super::words::{head_word, initials, normalized};
use crate::java::review::source::{Source, Span};
use crate::java::review::{Row, row};
use crate::java::tokens::Kind;
use regex::Regex;
use rustc_hash::FxHashSet;
use scopes::{is_derived, is_in_sight};
use serde_json::json;
use std::sync::OnceLock;

/// What a message says that something must be, and a message about the elements of a value.
fn patterns() -> &'static [Regex; 2] {
    static PATTERNS: OnceLock<[Regex; 2]> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            concat!(
                r#"(?i)^[`'"]?([a-z_$][0-9a-z_$]*)[`'"]?\s+"#,
                r"(?:must|should|is|are|was|cannot|can't|can not|may not|has|have|required|needs|not)(?-u:\b)",
            ),
            r"(?i)(?-u:\b)contain",
        ]
        .map(|pattern| Regex::new(pattern).expect("pattern"))
    })
}

fn is_check(name: &str) -> bool {
    matches!(
        name,
        "notNull"
            | "hasText"
            | "hasLength"
            | "notEmpty"
            | "notBlank"
            | "noNullElements"
            | "requireNonNull"
            | "checkNotNull"
            | "requireNotNull"
            | "isTrue"
            | "isFalse"
            | "state"
            | "checkArgument"
            | "checkState"
            | "require"
            | "check"
    )
}

fn is_bare_check(name: &str, kotlin: bool) -> bool {
    if kotlin {
        matches!(name, "requireNotNull" | "checkNotNull" | "require" | "check")
    } else {
        matches!(name, "requireNonNull" | "checkNotNull" | "checkArgument" | "checkState")
    }
}

fn is_precondition(source: &Source, call: &Call) -> bool {
    is_check(call.name)
        && match call.receiver {
            None => is_bare_check(call.name, source.kotlin),
            Some(receiver) => matches!(
                source.text(receiver.to - 1),
                "Assert" | "Objects" | "Preconditions" | "Validate"
            ),
        }
}

fn message_of<'a>(source: &Source<'a>, call: &Call) -> Option<&'a str> {
    if let Some(second) = call.arguments.get(1).filter(|second| second.len() == 1) {
        return literal_text(source.token(second.from));
    }
    let lambda = source.text(call.close + 1) == "{";
    literal_text(source.token(call.close + 2).filter(|_| lambda))
}

fn without_getter(name: &str) -> &str {
    ["get", "is", "has"]
        .iter()
        .filter_map(|prefix| name.strip_prefix(prefix))
        .find(|rest| rest.starts_with(|letter: char| letter.is_ascii_uppercase()))
        .unwrap_or(name)
}

/// The name that the message starts with, also with a small first letter.
fn named_in(message: &str) -> Option<[String; 2]> {
    let [subject, elements] = patterns();
    if elements.is_match(message) {
        return None;
    }
    let word = &subject.captures(message.trim())?[1];
    let mut rest = word.chars();
    let small = rest.next()?.to_lowercase().chain(rest).collect();
    Some([word.to_string(), small])
}

fn is_hook(name: &str) -> bool {
    name.strip_prefix("use")
        .is_some_and(|rest| rest.starts_with(|letter: char| letter.is_ascii_uppercase()))
}

/// Whether what is checked and the name mean the same.
fn describes(checked: &str, name: &str) -> bool {
    let whole = normalized(checked);
    whole == normalized(name)
        || normalized(without_getter(checked)) == normalized(name)
        || head_word(checked) == head_word(name)
        || whole == initials(name)
}

/// The value in sight that the message names instead of the checked one.
fn misnamed(source: &Source, call: &Call, subject: Span, message: &str) -> Option<String> {
    let checked: Vec<&str> = source
        .slice(subject)
        .iter()
        .filter(|token| token.kind == Kind::Identifier)
        .map(|token| token.text)
        .collect();
    let named = named_in(message)?;
    let described = checked
        .iter()
        .any(|checked| named.iter().any(|name| describes(checked, name)));
    if checked.is_empty() || described {
        return None;
    }
    let found = named
        .into_iter()
        .find(|name| !is_hook(name) && is_in_sight(source, name, call.index))?;
    let words: FxHashSet<String> = message
        .split(|letter: char| !(letter.is_ascii_alphanumeric() || matches!(letter, '_' | '$')))
        .map(normalized)
        .collect();
    let redundant = checked
        .iter()
        .any(|name| words.contains(&normalized(name)) || is_derived(source, name, &found));
    (!redundant).then_some(found)
}

pub fn rows(display: &str, source: &Source, calls: &[Call]) -> Vec<Row> {
    let checks = calls.iter().filter(|call| is_precondition(source, call));
    let found = checks.filter_map(|call| {
        let subject = *call.arguments.first()?;
        let named = misnamed(source, call, subject, message_of(source, call)?)?;
        let checked = short(&source.joined(subject));
        Some(row(display, call.line, json!({ "name": named, "key": checked })))
    });
    found.collect()
}
