//! What a counter is handed on as, and which conditions compare it with a small limit.
use crate::java::review::source::{At, Source, Span};

const MAX_DEPTH: f64 = 500.0;
const MODIFIER_REACH: At = 4;

/// A condition and the outcome of it that lets a call happen: `holds` when the call needs it to be false.
#[derive(Clone, Copy)]
pub struct Claim {
    pub test: Span,
    pub holds: bool,
}

fn number_of(text: &str) -> Option<f64> {
    let digits = text.strip_suffix(['l', 'L']).unwrap_or(text);
    let whole = digits.starts_with(|first: char| first.is_ascii_digit())
        && digits.bytes().all(|byte| byte.is_ascii_digit() || byte == b'_');
    whole.then(|| digits.replace('_', "").parse().ok()).flatten()
}

fn is_fixed(source: &Source, name: At) -> bool {
    if source.kotlin {
        source.text(name - 1) == "val"
    } else {
        source.has_text(Span::new((name - MODIFIER_REACH).max(0), name), |text| text == "final")
    }
}

fn ends_value(source: &Source, index: At) -> bool {
    index + 1 >= source.len()
        || source.text(index + 1) == ";"
        || (source.kotlin && source.line(index + 1) != source.line(index))
}

/// What one mention of a name gives it: nothing, a value that is no known number, or a number.
fn value_given(source: &Source, index: At, user: Option<usize>) -> Option<Option<f64>> {
    let typed = source.kotlin && source.text(index + 1) == ":";
    let equals = index + if typed { 3 } else { 1 };
    if source.text(equals) != "=" {
        return (typed || matches!(source.text(index - 1), "val" | "var")).then_some(None);
    }
    let owner = source.frame_at(index);
    let constant = (owner.is_none() || owner == user) && is_fixed(source, index) && ends_value(source, equals + 1);
    Some(number_of(source.text(equals + 1)).filter(|_| constant))
}

/// The value of a one-token span: a number, or a name that the file gives one number.
fn whole_number(source: &Source, span: Span) -> Option<f64> {
    if span.len() != 1 {
        return None;
    }
    let text = source.text(span.from);
    if let Some(number) = number_of(text) {
        return Some(number);
    }
    if source.frames.iter().any(|frame| frame.has_param(text)) {
        return None;
    }
    let user = source.frame_at(span.from);
    let mut given = (0..source.len())
        .filter(|index| source.text(*index) == text)
        .filter_map(|index| value_given(source, index, user));
    given.next().filter(|_| given.next().is_none()).flatten()
}

fn unwrapped(source: &Source, span: Span) -> Span {
    let mut span = span;
    while source.text(span.from) == "(" && source.partner(span.from) == span.to - 1 {
        span = Span::new(span.from + 1, span.to - 1);
    }
    span
}

/// What a value adds to a counter: 0 for the counter itself, a whole number for a sum with it.
pub fn step_from(source: &Source, value: Span, counter: &str) -> Option<f64> {
    let Span { from, to } = unwrapped(source, value);
    if to == from + 1 && source.text(from) == counter {
        return Some(0.0);
    }
    let first = source.text(from) == counter;
    if to - from != 3 || source.text(from + 1) != "+" || first == (source.text(from + 2) == counter) {
        return None;
    }
    let at = if first { to - 1 } else { from };
    whole_number(source, Span::new(at, at + 1)).filter(|step| *step != 0.0)
}

/// The parts of a span between the separators outside its brackets.
pub fn split_at(source: &Source, span: Span, separator: &str) -> Vec<Span> {
    let mut parts = Vec::new();
    let mut start = span.from;
    for index in source.top_level(span) {
        if source.text(index) == separator {
            parts.push(Span::new(start, index));
            start = index + 1;
        }
    }
    parts.push(Span::new(start, span.to));
    parts
}

fn mirrored(order: &str) -> &str {
    match order {
        ">" => "<",
        ">=" => "<=",
        "<" => ">",
        "<=" => ">=",
        other => other,
    }
}

fn is_past(order: &str, holds: bool) -> bool {
    if holds {
        matches!(order, ">" | ">=" | "!=")
    } else {
        matches!(order, "<" | "<=" | "==")
    }
}

fn compares_past(source: &Source, claim: Claim, counter: &str) -> bool {
    let Claim { test, holds } = claim;
    let Some(at) = source
        .top_level(test)
        .find(|index| matches!(source.text(*index), ">" | ">=" | "!=" | "<" | "<=" | "=="))
    else {
        return false;
    };
    let order = source.text(at);
    let (left, right) = (Span::new(test.from, at), Span::new(at + 1, test.to));
    [(left, order, right), (right, mirrored(order), left)]
        .into_iter()
        .any(|(value, order, limit)| {
            is_past(order, holds)
                && step_from(source, value, counter).is_some()
                && whole_number(source, limit).is_some_and(|limit| limit <= MAX_DEPTH)
        })
}

fn parts_of(source: &Source, claim: Claim) -> Vec<Claim> {
    let Claim { test, holds } = claim;
    let claims = |parts: Vec<Span>| parts.into_iter().map(|test| Claim { test, holds }).collect();
    let either = split_at(source, test, "||");
    if either.len() > 1 {
        return if holds { claims(either) } else { Vec::new() };
    }
    let both = split_at(source, test, "&&");
    if both.len() > 1 {
        return if holds { Vec::new() } else { claims(both) };
    }
    let inner = Span::new(test.from + 1, test.to);
    if source.text(test.from) == "!" && source.partner(inner.from) == test.to - 1 {
        return vec![Claim {
            test: inner,
            holds: !holds,
        }];
    }
    Vec::new()
}

/// Whether a claim, or a part of it that has to be so too, compares the counter with a small limit.
pub fn is_settled_past(source: &Source, claim: Claim, counter: &str) -> bool {
    let mut claims = vec![claim];
    while let Some(Claim { test, holds }) = claims.pop() {
        let current = Claim {
            test: unwrapped(source, test),
            holds,
        };
        let parts = parts_of(source, current);
        if parts.is_empty() && compares_past(source, current, counter) {
            return true;
        }
        claims.extend(parts);
    }
    false
}
