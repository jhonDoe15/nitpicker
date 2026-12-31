//! Which code asks whether a value is `null`.
use crate::java::review::source::{At, Source, Span};
use crate::java::tokens::Kind;

fn is_equality(text: &str) -> bool {
    matches!(text, "==" | "!=")
}

fn is_guard_name(callee: &str) -> bool {
    const PARTS: [&str; 9] = [
        "null", "empty", "blank", "valid", "check", "require", "assert", "verify", "present",
    ];
    let callee = callee.to_ascii_lowercase();
    PARTS.iter().any(|part| callee.contains(part))
}

fn is_predicate_name(callee: &str) -> bool {
    ["is", "has", "can", "exists", "supports"].iter().any(|prefix| {
        callee
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(|letter: char| letter.is_ascii_uppercase()))
    })
}

/// Whether the tokens from `start` to `close` are compared to `null`.
fn is_compared(source: &Source, start: At, close: At) -> bool {
    (is_equality(source.text(close + 1)) && source.text(close + 2) == "null")
        || (is_equality(source.text(start - 1)) && source.text(start - 2) == "null")
}

pub fn is_argument(source: &Source, at: At) -> bool {
    matches!(source.text(at - 1), "(" | ",") && matches!(source.text(at + 1), ")" | ",")
}

pub fn is_guard(source: &Source, at: At) -> bool {
    let callee = || source.text(source.opener(at) - 1);
    is_compared(source, at, at)
        || source.text(at + 1) == "instanceof"
        || source.text(at - 1) == "assert"
        || (is_argument(source, at) && (is_guard_name(callee()) || is_predicate_name(callee())))
}

/// Whether the result of a call is checked where it stands.
pub fn is_checked_in_place(source: &Source, start: At, close: At) -> bool {
    is_compared(source, start, close)
        || (source.text(start - 1) == "("
            && source.text(close + 1) == ")"
            && is_guard_name(source.text(source.opener(start) - 1)))
}

/// Whether the same call was compared to `null` earlier in the method.
pub fn is_checked_before(source: &Source, body: Span, start: At, close: At) -> bool {
    let call = source.slice(Span::new(start, close + 1));
    let length = close + 1 - start;
    (body.from..start).any(|index| {
        source.text(index) == call[0].text
            && is_equality(source.text(index + length))
            && source.text(index + length + 1) == "null"
            && (0..length)
                .zip(call)
                .all(|(offset, token)| source.text(index + offset) == token.text)
    })
}

/// The place before what is cast, and the last word of the cast.
pub fn before_cast<'a>(source: &Source<'a>, start: At) -> Option<(At, Option<&'a str>)> {
    if source.text(start - 1) != ")" {
        return Some((start - 1, None));
    }
    let open = source.partner(start - 1);
    let inside = source.slice(Span::new(open + 1, start - 1));
    let typed = inside
        .iter()
        .all(|token| token.kind == Kind::Identifier || ".<>[]?".contains(token.text));
    let last = inside.last()?;
    typed.then_some((open - 1, Some(last.text)))
}
