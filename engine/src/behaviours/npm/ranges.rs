//! npm's range syntax read as spans of versions, to tell whether a declared range lies inside a behaviour's range.
use super::super::{Answer, range::Release};

/// The versions from `from` up to but not including `before`.
#[derive(Clone, Copy, PartialEq)]
struct Span {
    from: Release,
    before: Option<Release>,
}

pub struct Spans(Vec<Span>);

const START: Release = (0, 0, 0);
const ALL: Span = Span {
    from: START,
    before: None,
};
const OPERATORS: [&str; 8] = [">=", "<=", ">", "<", "=", "^", "~>", "~"];

fn floor(parts: &[u64]) -> Release {
    let part = |at: usize| parts.get(at).copied().unwrap_or_default();
    (part(0), part(1), part(2))
}

/// The first version after all that start with `parts[..=index]`.
fn after(parts: &[u64], index: usize) -> Release {
    let mut next = parts[..=index].to_vec();
    next[index] += 1;
    floor(&next)
}

/// The numbers a version gives, up to the first `x` or `*`: `5.x` gives one, `*` none.
fn parts_of(version: &str) -> Option<Vec<u64>> {
    let core = version
        .trim_start_matches('v')
        .split(['-', '+'])
        .next()
        .unwrap_or_default();
    let pieces: Vec<&str> = core
        .split('.')
        .take_while(|piece| !matches!(*piece, "x" | "X" | "*" | ""))
        .collect();
    let parts: Option<Vec<u64>> = pieces
        .iter()
        .map(|piece| {
            if piece.bytes().all(|byte| byte.is_ascii_digit()) {
                piece.parse().ok()
            } else {
                None
            }
        })
        .collect();
    parts.filter(|parts| parts.len() <= 3)
}

fn comparator(text: &str) -> Option<Span> {
    let operator = OPERATORS
        .into_iter()
        .find(|operator| text.starts_with(operator))
        .unwrap_or_default();
    let version = &text[operator.len()..];
    let parts = parts_of(version).filter(|_| !version.is_empty())?;
    let from = floor(&parts);
    let Some(last) = parts.len().checked_sub(1) else {
        return (!matches!(operator, "<" | ">")).then_some(ALL);
    };
    let caret = parts.iter().position(|part| *part > 0).unwrap_or(last);
    Some(match operator {
        ">=" => Span { from, before: None },
        ">" => Span {
            from: after(&parts, last),
            before: None,
        },
        "<" => Span {
            from: START,
            before: Some(from),
        },
        "<=" => Span {
            from: START,
            before: Some(after(&parts, last)),
        },
        "^" => Span {
            from,
            before: Some(after(&parts, caret)),
        },
        "~" | "~>" => Span {
            from,
            before: Some(after(&parts, last.min(1))),
        },
        _ => Span {
            from,
            before: Some(after(&parts, last)),
        },
    })
}

fn overlap(left: Span, right: Span) -> Span {
    let before = match (left.before, right.before) {
        (Some(left), Some(right)) => Some(left.min(right)),
        (left, right) => left.or(right),
    };
    Span {
        from: left.from.max(right.from),
        before,
    }
}

fn is_empty(span: Span) -> bool {
    span.before.is_some_and(|before| before <= span.from)
}

/// One alternative of a range: comparators that all hold, or `1.2.3 - 2.3`.
fn alternative(text: &str) -> Option<Span> {
    if let Some((lowest, highest)) = text.split_once(" - ") {
        let span = overlap(
            comparator(&format!(">={}", lowest.trim()))?,
            comparator(&format!("<={}", highest.trim()))?,
        );
        return Some(span).filter(|span| !is_empty(*span));
    }
    let mut span = ALL;
    let mut operator = "";
    for word in text.split_whitespace() {
        if OPERATORS.contains(&word) {
            operator = word;
            continue;
        }
        span = overlap(span, comparator(&format!("{operator}{word}"))?);
        operator = "";
    }
    (operator.is_empty() && !is_empty(span)).then_some(span)
}

impl Spans {
    pub fn read(range: &str) -> Option<Self> {
        range
            .split("||")
            .map(alternative)
            .collect::<Option<Vec<Span>>>()
            .map(Self)
    }

    pub fn contains(&self, version: Release) -> bool {
        self.0
            .iter()
            .any(|span| version >= span.from && span.before.is_none_or(|before| version < before))
    }

    /// Whether these declared versions lie inside `behaviour`.
    pub fn answer(&self, behaviour: &Self) -> Answer {
        let inside = |span: &Span| behaviour.0.iter().any(|outer| overlap(*span, *outer) == *span);
        let outside = |span: &Span| behaviour.0.iter().all(|outer| is_empty(overlap(*span, *outer)));
        if self.0.iter().all(inside) {
            Answer::Holds
        } else if self.0.iter().all(outside) {
            Answer::Differs
        } else {
            Answer::Unknown
        }
    }
}
