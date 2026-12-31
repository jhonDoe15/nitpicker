//! `AffixRemovedByReplace`: a `replace` meant for the end or the start of a text that removes the match anywhere.
use super::names::{is_directory, is_string};
use crate::java::review::call_texts::calls::{Call, last_name, literal_text, short, statement_start, string_names};
use crate::java::review::call_texts::words::words;
use crate::java::review::source::{At, Source, Span};
use crate::java::review::{Row, row};
use serde_json::json;

const SUFFIX: &str = "suffix";
const PREFIX: &str = "prefix";

fn is_file_ending(text: &str) -> bool {
    text.strip_prefix('.').is_some_and(|ending| {
        (1..=8).contains(&ending.len()) && ending.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

fn affix_kind(source: &Source, pattern: Span, replacement: &str) -> Option<&'static str> {
    if let Some(text) = literal_text(source.only(pattern)) {
        return (is_file_ending(text) && replacement.is_empty()).then_some(SUFFIX);
    }
    let name = last_name(source, pattern);
    let last = name.and_then(|name| words(name).pop()).unwrap_or_default();
    let affix = last == SUFFIX || last == PREFIX || is_directory(name);
    (affix && matches!(replacement, "" | "~")).then_some(if last == SUFFIX { SUFFIX } else { PREFIX })
}

/// Where the statement of a call starts, with the condition of the `if` whose block it starts.
fn guard_start(source: &Source, receiver: Span) -> At {
    let start = statement_start(source, receiver.from);
    let before = (0..start).rev().find(|index| source.text(*index) != "{");
    let condition = before
        .filter(|close| source.text(*close) == ")")
        .map_or(-1, |close| source.partner(close));
    if condition >= 0 && source.text(condition - 1) == "if" {
        condition
    } else {
        start
    }
}

/// Whether the text is known to start or end with what is replaced.
fn is_guarded(source: &Source, calls: &[Call], call: &Call, (receiver, pattern): (Span, Span)) -> bool {
    let from = guard_start(source, receiver);
    let pattern = source.joined(pattern);
    calls.iter().any(|other| {
        matches!(other.name, "startsWith" | "endsWith")
            && other.index >= from
            && other.index < call.index
            && matches!(other.arguments[..], [argument] if source.joined(argument) == pattern)
    })
}

pub fn rows(display: &str, source: &Source, calls: &[Call]) -> Vec<Row> {
    let replaces = || calls.iter().filter(|call| call.name == "replace");
    if replaces().next().is_none() {
        return Vec::new();
    }
    let strings = string_names(source);
    let found = replaces().filter_map(|call| {
        let (receiver, [pattern, last]) = (call.receiver?, &call.arguments[..]) else {
            return None;
        };
        let replacement = literal_text(source.only(*last))?;
        let plain = receiver.len() == 1 || source.text(receiver.from) == "this";
        if !is_string(source, receiver, &strings, plain) {
            return None;
        }
        let kind = affix_kind(source, *pattern, replacement)?;
        let text = short(&source.joined(call.whole()));
        (!is_guarded(source, calls, call, (receiver, *pattern))).then(|| {
            row(
                display,
                call.line,
                json!({ "name": call.name, "kind": kind, "key": text }),
            )
        })
    });
    found.collect()
}
