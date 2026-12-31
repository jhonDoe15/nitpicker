//! A value put into an HTML string as it is.
mod context;
mod names;
mod safe;
#[cfg(test)]
mod tests;

use crate::java::review::source::{At, MemberCall, Source, Span};
use crate::java::review::{Row, row};
use crate::java::tokens::{Kind, Token, is_space, template};
use context::is_diagnostic;
use regex::Regex;
use safe::Safe;
use serde_json::json;
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::OnceLock;

const TAGS: [&str; 48] = [
    "a", "b", "body", "br", "button", "code", "div", "em", "form", "h1", "h2", "h3", "h4", "h5", "h6", "head", "hr",
    "html", "i", "iframe", "img", "input", "label", "li", "link", "meta", "ol", "option", "p", "pre", "script",
    "section", "select", "small", "span", "strong", "style", "svg", "table", "tbody", "td", "textarea", "th", "thead",
    "title", "tr", "u", "ul",
];

struct Patterns {
    /// The placeholder of an option in a usage text, such as `--port=<port>`.
    option: Regex,
    /// A verb of a format string, its letter as the group.
    verb: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    let regex = |pattern: &str| Regex::new(pattern).expect("pattern");
    PATTERNS.get_or_init(|| Patterns {
        option: regex("--[0-9A-Za-z_-]+[ =]<[0-9A-Za-z_-]+>"),
        verb: regex(r"%(?:[0-9]+\$)?[-+# ,(0-9]*(?:\.[0-9]+)?([a-zA-Z%])"),
    })
}

/// Whether a `<` at `at` opens a tag of HTML: not after a word or a bracket, as a comparison or a type does.
fn opens_tag(text: &str, at: usize) -> bool {
    let before = text[..at].chars().next_back();
    if before.is_some_and(|before| before.is_ascii_alphanumeric() || matches!(before, '_' | ')' | ']')) {
        return false;
    }
    let rest = &text[at + 1..];
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let length = rest.bytes().take_while(u8::is_ascii_alphanumeric).count();
    let after = rest[length..].chars().next();
    length > 0
        && TAGS.contains(&&rest[..length])
        && after.is_none_or(|after| is_space(after) || matches!(after, '>' | '/' | '\\'))
}

fn is_markup(token: Token) -> bool {
    if token.kind != Kind::String || !token.text.contains('<') {
        return false;
    }
    let text = patterns().option.replace_all(token.text, "");
    text.match_indices('<').any(|(at, _)| opens_tag(&text, at))
}

/// The operands of the sum that a span is.
fn operands(source: &Source, span: Span) -> Vec<Span> {
    let mut found = Vec::new();
    let mut start = span.from;
    for index in source.top_level(span) {
        if source.text(index) == "+" && !source.text(index + 1).starts_with('+') {
            found.push(Span::new(start, index));
            start = index + 1;
        }
    }
    found.push(Span::new(start, span.to));
    found
}

/// The expression around a token, up to the brackets around it or what separates it from others there.
fn expression_around(source: &Source, index: At) -> Span {
    let boundary = source.opener(index);
    let closing = if boundary >= 0 { source.partner(boundary) } else { -1 };
    let end = if closing > boundary { closing } else { source.len() };
    let stops =
        |at: &At| matches!(source.text(*at), "," | ";" | "=" | "return" | "{" | "}") && source.opener(*at) == boundary;
    Span::new(
        (boundary + 1..index)
            .rfind(stops)
            .map_or((boundary + 1).min(index), |at| at + 1),
        (index + 1..end).find(stops).unwrap_or(end.max(index + 1)),
    )
}

/// The sum around a string of markup and its first operand that is not safe.
fn unsafe_operand(source: &Source, index: At, safe: &Safe) -> Option<(Span, Span)> {
    let span = expression_around(source, index);
    let operands = operands(source, span);
    let marked = operands
        .iter()
        .any(|operand| source.only(*operand).is_some_and(is_markup));
    if operands.len() < 2 || !marked {
        return None;
    }
    let bad = operands
        .into_iter()
        .find(|operand| operand.len() > 0 && !safe.is_value(source, *operand))?;
    Some((span, bad))
}

fn unsafe_template<'a>(token: Token<'a>, safe: &Safe) -> Option<&'a str> {
    template().captures_iter(token.text).find_map(|found| {
        let (code, name) = (found.get(1), found.get(2));
        match (code, name) {
            (_, Some(name)) => (!safe.is_name(name.as_str())).then_some(name.as_str()),
            (Some(code), None) => (!safe.is_code(code.as_str())).then_some(code.as_str()),
            (None, None) => None,
        }
    })
}

fn format_of<'a>(source: &Source<'a>, call: &MemberCall<'a>) -> Option<(Token<'a>, Vec<Span>)> {
    let (format, values) = if call.name == "formatted" {
        (source.token(call.dot - 1), &call.arguments[..])
    } else {
        let (format, values) = call.arguments.split_first()?;
        (source.only(*format), values)
    };
    Some((format.filter(|format| is_markup(*format))?, values.to_vec()))
}

/// The arguments that a format string of markup puts in as text and that are not safe.
fn unsafe_arguments(source: &Source, call: &MemberCall, safe: &Safe) -> Vec<Span> {
    let Some((format, values)) = format_of(source, call) else {
        return Vec::new();
    };
    let block = format.text.starts_with("\"\"\"") && format.template_names(source.kotlin).is_empty();
    let text = if block {
        Cow::Borrowed(format.text)
    } else {
        source.string_value(format).unwrap_or_default()
    };
    let verbs = patterns().verb.captures_iter(&text).filter_map(|found| found.get(1));
    verbs
        .map(|verb| verb.as_str().to_string())
        .filter(|verb| !matches!(verb.as_str(), "%" | "n"))
        .zip(values)
        .filter(|(verb, value)| matches!(verb.as_str(), "s" | "S") && !safe.is_value(source, *value))
        .map(|(_, value)| value)
        .collect()
}

pub fn rows(display: &str, source: &Source) -> Vec<Row> {
    let marked: Vec<(At, Token)> = (0..source.len())
        .filter_map(|index| Some((index, source.token(index)?)))
        .filter(|(index, token)| is_markup(*token) && !is_diagnostic(source, *index))
        .collect();
    let mut formats = source.member_calls(&["format", "formatted"]);
    formats.retain(|call| format_of(source, call).is_some() && !is_diagnostic(source, call.open));
    if marked.is_empty() && formats.is_empty() {
        return Vec::new();
    }
    let safe = Safe::read(source);
    let mut rows = Vec::new();
    let mut add = |index: At, value: &str| {
        let method = source.frame_at(index).map(|frame| source.frames[frame].name);
        rows.push(row(
            display,
            source.line(index),
            json!({ "name": value, "method": method }),
        ));
    };
    let mut seen = HashSet::new();
    for (index, token) in marked {
        if let Some(value) = Some(token)
            .filter(|token| !token.template_names(source.kotlin).is_empty())
            .and_then(|token| unsafe_template(token, &safe))
        {
            add(index, value);
        }
        if let Some((sum, bad)) = unsafe_operand(source, index, &safe)
            && seen.insert(sum.from)
        {
            add(index, &source.joined(bad));
        }
    }
    for call in formats {
        for value in unsafe_arguments(source, &call, &safe) {
            add(call.open - 1, &source.joined(value));
        }
    }
    rows
}
