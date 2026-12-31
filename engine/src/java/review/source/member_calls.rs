//! Calls on an object: `receiver.name(arguments)`.
use super::{At, Source, Span};
use crate::java::tokens::{Kind, Token};
use std::borrow::Cow;

pub struct MemberCall<'a> {
    pub name: &'a str,
    /// The `.` or `?.` before the name.
    pub dot: At,
    pub open: At,
    pub close: At,
    pub arguments: Vec<Span>,
}

pub fn is_dot(text: &str) -> bool {
    matches!(text, "." | "?.")
}

fn unescaped(body: &str) -> String {
    let mut text = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find('\\') {
        text.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let hex = rest
            .strip_prefix('u')
            .and_then(|digits| digits.get(..4))
            .filter(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit()));
        if let Some(code) = hex.and_then(|digits| u32::from_str_radix(digits, 16).ok()) {
            text.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
            rest = &rest[5..];
            continue;
        }
        let Some(escaped) = rest.chars().next() else {
            text.push('\\');
            break;
        };
        match escaped {
            'n' => text.push('\n'),
            't' => text.push('\t'),
            'r' => text.push('\r'),
            'b' => text.push('\u{8}'),
            'f' => text.push('\u{C}'),
            '0' => text.push('\0'),
            '\n' => text.push_str("\\\n"),
            other => text.push(other),
        }
        rest = &rest[escaped.len_utf8()..];
    }
    text.push_str(rest);
    text
}

impl<'a> Source<'a> {
    /// The calls on an object of the methods with these names.
    pub fn member_calls(&self, names: &[&str]) -> Vec<MemberCall<'a>> {
        let calls = (1..self.len()).filter_map(|index| {
            let name = self.text(index);
            let close = self.partner(index + 1);
            let called = names.contains(&name)
                && is_dot(self.text(index - 1))
                && self.text(index + 1) == "("
                && self.is_name(index)
                && close > index;
            called.then(|| MemberCall {
                name,
                dot: index - 1,
                open: index + 1,
                close,
                arguments: self.split(Span::new(index + 2, close)),
            })
        });
        calls.collect()
    }

    /// The value of a plain string without templates.
    pub fn string_value<'t>(&self, token: Token<'t>) -> Option<Cow<'t, str>> {
        if token.kind != Kind::String
            || token.text.starts_with("\"\"\"")
            || !token.template_names(self.kotlin).is_empty()
        {
            return None;
        }
        let mut inner = token.text.chars();
        inner.next();
        inner.next_back();
        let body = inner.as_str();
        Some(if body.contains('\\') {
            Cow::Owned(unescaped(body))
        } else {
            Cow::Borrowed(body)
        })
    }

    /// The token of a span of one.
    pub fn only(&self, span: Span) -> Option<Token<'a>> {
        self.token(span.from).filter(|_| span.len() == 1)
    }
}
