//! `AffixWithoutBoundary`: a `startsWith` or `endsWith` on a path or a host that also accepts longer names.
pub mod boundaries;
mod names;
pub mod replaces;

use super::calls::{Call, condition_end, last_name, literal_text, short, statement_start, string_names};
use crate::java::review::source::{At, Source, Span};
use crate::java::review::{Row, row};
use boundaries::{ends_with_boundary, starts_with_boundary};
use names::{is_directory, is_host, is_location, is_string};
use regex::Regex;
use serde_json::json;
use std::sync::OnceLock;

const LOOKAHEAD: At = 60;

fn patterns() -> &'static [Regex; 3] {
    static PATTERNS: OnceLock<[Regex; 3]> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [r"(?i)^https?://[^/]+$", r"^(?:[/~@]|[0-9A-Za-z_.-]+/)", r"[\p{L}\p{N}]"]
            .map(|pattern| Regex::new(pattern).expect("pattern"))
    })
}

struct Found<'c, 'a> {
    call: &'c Call<'a>,
    receiver: Span,
    argument: Span,
}

fn has_templates(source: &Source, index: At) -> bool {
    source
        .token(index)
        .is_some_and(|token| !token.template_names(source.kotlin).is_empty())
}

/// The value of a plain string without escapes.
fn plain_literal<'a>(source: &Source<'a>, span: Span) -> Option<&'a str> {
    let token = source.only(span).filter(|_| !has_templates(source, span.from));
    literal_text(token.filter(|token| token.text.starts_with('"'))).filter(|text| !text.contains(['"', '\\', '\n']))
}

/// The start of a text that is put together from a literal and other values.
fn built_literal<'a>(source: &Source<'a>, span: Span) -> Option<&'a str> {
    let joined = span.len() > 2 && source.text(span.from + 1) == "+";
    let template = span.len() == 1 && has_templates(source, span.from);
    literal_text(source.token(span.from).filter(|_| joined || template))
}

fn prefix_kind(source: &Source, found: &Found) -> Option<&'static str> {
    let [origin, path_shaped, _] = patterns();
    let Found { receiver, argument, .. } = *found;
    if let Some(plain) = plain_literal(source, argument) {
        return origin.is_match(plain).then_some("origin");
    }
    let located = || is_location(last_name(source, receiver));
    let prefix = if let Some(built) = built_literal(source, argument) {
        path_shaped.is_match(built) && located()
    } else {
        let name = last_name(source, argument);
        is_directory(name) || (name.is_some_and(|name| name.eq_ignore_ascii_case("prefix")) && located())
    };
    (prefix && !ends_with_boundary(source, argument)).then_some("prefix")
}

fn suffix_kind(source: &Source, found: &Found) -> Option<&'static str> {
    let Found { receiver, argument, .. } = *found;
    let literal = plain_literal(source, argument);
    if literal.is_some_and(|literal| !patterns()[2].is_match(literal)) {
        return None;
    }
    let host = is_host(last_name(source, argument)) || (literal.is_some() && is_host(last_name(source, receiver)));
    (host && !starts_with_boundary(source, argument)).then_some("suffix")
}

/// Whether a text compares the length of `own` with `length`.
fn compares_length(text: &str, own: &str, length: &str) -> bool {
    text.match_indices(own).any(|(at, _)| {
        let rest = &text[at + own.len()..];
        let rest = rest.strip_prefix("()").unwrap_or(rest);
        let operator = rest.len() - rest.trim_start_matches(['=', '!', '<', '>']).len();
        (1..=operator).any(|end| rest[end..].starts_with(length))
    })
}

/// Whether the code around a check looks at the character after the affix, or at the length.
fn checks_length(source: &Source, found: &Found, from: At, (receiver, argument): (&str, &str)) -> bool {
    let window = source.joined(Span::new(from, found.call.close + LOOKAHEAD));
    let length = format!("{argument}.length");
    ["charAt(", "get(", "at(", "["]
        .iter()
        .any(|read| window.contains(&format!("{read}{length}")))
        || compares_length(&window, &format!("{receiver}.length"), &length)
}

fn is_guarded(source: &Source, calls: &[Call], found: &Found) -> bool {
    let from = statement_start(source, found.receiver.from);
    let to = condition_end(source, found.call.close);
    let statement = source.joined(Span::new(from, to));
    let receiver = source.joined(found.receiver);
    let argument = source.joined(found.argument);
    let equal = [
        format!("{receiver}.equals({argument})"),
        format!("{argument}.equals({receiver})"),
        format!("{receiver}=={argument}"),
        format!("{argument}=={receiver}"),
    ];
    if equal.iter().any(|form| statement.contains(form.as_str()))
        || checks_length(source, found, from, (&receiver, &argument))
    {
        return true;
    }
    calls
        .iter()
        .filter(|other| other.index >= from && other.index < to)
        .filter_map(|other| Some((other, other.single()?)))
        .any(|(other, (on, given))| {
            let on = source.joined(on);
            let leading = other.name == "startsWith" && on == argument && starts_with_boundary(source, given);
            let bounded = other.index != found.call.index
                && on == receiver
                && source.joined(given).contains(&argument)
                && ends_with_boundary(source, given);
            leading || bounded
        })
}

pub fn rows(display: &str, source: &Source, calls: &[Call]) -> Vec<Row> {
    let checks = || {
        calls
            .iter()
            .filter(|call| matches!(call.name, "startsWith" | "endsWith"))
    };
    if checks().next().is_none() {
        return Vec::new();
    }
    let strings = string_names(source);
    let found = checks().filter_map(|call| {
        let (receiver, argument) = call.single()?;
        let member = receiver.len() == 3 && source.text(receiver.from) == "this";
        if !is_string(source, receiver, &strings, receiver.len() == 1 || member) {
            return None;
        }
        let found = Found {
            call,
            receiver,
            argument,
        };
        let kind = match call.name {
            "startsWith" => prefix_kind(source, &found),
            _ => suffix_kind(source, &found),
        }?;
        let text = short(&source.joined(call.whole()));
        (!is_guarded(source, calls, &found)).then(|| {
            row(
                display,
                call.line,
                json!({ "name": call.name, "kind": kind, "key": text }),
            )
        })
    });
    found.collect()
}
