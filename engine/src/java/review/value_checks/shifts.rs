//! `BackoffShiftOverflow`: a delay multiplied by `1 << attempt` with no limit on the attempt.
use super::{Found, found};
use crate::java::review::source::{At, Frame, Source, Span, is_relation};
use crate::java::tokens::Token;

const SAFE_BOUND: f64 = 30.0;

const HINTS: [&str; 9] = [
    "attempt", "retry", "retries", "tries", "backoff", "delay", "wait", "sleep", "failure",
];

struct Exponent {
    text: String,
    limit: Option<f64>,
}

fn exponent_of(source: &Source, from: At) -> Option<Exponent> {
    if source.text(from) == "Math" && source.text(from + 1) == "." && source.text(from + 2) == "min" {
        let open = from + 3;
        let inner = source.slice(Span::new(open + 1, source.partner(open)));
        let comma = inner.iter().position(|token| token.text == ",");
        let text = |tokens: &[Token]| tokens.iter().map(|token| token.text).collect::<String>();
        let last = text(&inner[comma.map_or(0, |comma| comma + 1)..]);
        let shown = &inner[..comma.unwrap_or(inner.len().saturating_sub(1))];
        return Some(Exponent {
            text: text(shown),
            limit: Some(number(last.strip_suffix(['l', 'L']).unwrap_or(&last))),
        });
    }
    let named = source.is_name(from) && !matches!(source.text(from + 1), "." | "(" | "[");
    named.then(|| Exponent {
        text: source.text(from).to_string(),
        limit: None,
    })
}

/// The number a text stands for, as JavaScript's `Number` reads one a program can hold.
fn number(text: &str) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let radix = |digits: &str, radix| match u64::from_str_radix(digits, radix) {
        Ok(value) if !digits.starts_with('+') => value as f64,
        _ => f64::NAN,
    };
    match text.get(..2) {
        Some("0x" | "0X") => radix(&text[2..], 16),
        Some("0b" | "0B") => radix(&text[2..], 2),
        _ if text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || b".eE+-".contains(&byte)) =>
        {
            text.parse().unwrap_or(f64::NAN)
        }
        _ => f64::NAN,
    }
}

fn is_multiplied(source: &Source, shift: At) -> bool {
    let open = source.opener(shift);
    source.text(open) == "(" && (source.text(open - 1) == "*" || source.text(source.partner(open) + 1) == "*")
}

fn is_unbounded(source: &Source, frame: &Frame, exponent: &Exponent) -> bool {
    if let Some(limit) = exponent.limit {
        return limit.is_nan() || limit > SAFE_BOUND;
    }
    !(frame.body.from..frame.body.to).any(|index| {
        source.text(index) == exponent.text
            && (is_relation(source.text(index + 1)) || is_relation(source.text(index - 1)))
    })
}

fn is_hint(text: &str) -> bool {
    let text = text.to_lowercase();
    HINTS.iter().any(|hint| text.contains(hint))
}

pub fn find(source: &Source, frame: &Frame) -> Vec<Found> {
    (frame.body.from + 1..frame.body.to)
        .filter(|index| {
            matches!(source.text(*index), "<<" | "shl")
                && matches!(source.text(index - 1), "1" | "1L" | "1l")
                && is_multiplied(source, *index)
        })
        .filter_map(|index| {
            let exponent = exponent_of(source, index + 1)?;
            ((is_hint(&exponent.text) || is_hint(frame.name)) && is_unbounded(source, frame, &exponent))
                .then(|| found(source.line(index), &exponent.text))
        })
        .collect()
}
