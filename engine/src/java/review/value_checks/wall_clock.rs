//! `WallClockElapsed`: a time read from the wall clock that only measures how long something took.
use super::{Found, found};
use crate::java::review::source::{At, Frame, Source, Span, is_relation};

fn is_wall_call(source: &Source, index: At) -> bool {
    if source.text(index - 1) != "." {
        return false;
    }
    let owner = source.text(index - 2);
    let called = source.text(index + 1) == "(";
    match source.text(index) {
        "currentTimeMillis" => owner == "System",
        "now" => {
            called
                && matches!(
                    owner,
                    "Instant" | "LocalDateTime" | "ZonedDateTime" | "OffsetDateTime" | "LocalTime"
                )
        }
        "instant" | "millis" => called && owner.to_lowercase().contains("clock"),
        _ => false,
    }
}

fn is_wall_read(source: &Source, span: Span) -> bool {
    (span.from..span.to.min(source.len())).any(|index| is_wall_call(source, index))
}

fn is_recorder(text: &str) -> bool {
    ["record", "observe", "timing", "distribution"]
        .iter()
        .any(|start| text.starts_with(start))
}

/// Whether a use takes the time from a later reading of the clock.
fn is_elapsed(source: &Source, method: Span, index: At, walls: &[&str]) -> bool {
    let subtracted = source.text(index - 1) == "-"
        && (is_wall_read(source, Span::new(method.from.max(index - 8), index - 1))
            || walls.contains(&source.text(index - 2)));
    subtracted
        || (source.text(index - 2) == "between"
            && source.text(index - 1) == "("
            && is_wall_read(source, Span::new(index, index + 12)))
}

fn statement_start(source: &Source, method: Span, index: At) -> At {
    (method.from + 1..=index)
        .rev()
        .find(|start| {
            matches!(source.text(start - 1), ";" | "{" | "}") || (source.kotlin && source.starts_line(*start))
        })
        .unwrap_or(method.from)
}

/// Whether the statement compares the time or records it.
fn is_used_as_limit(source: &Source, method: Span, index: At) -> bool {
    let end = source.statement_stop(index).0;
    (statement_start(source, method, index)..end).any(|at| {
        is_relation(source.text(at)) || (is_recorder(source.text(at)) && at + 1 < end && source.text(at + 1) == "(")
    })
}

fn reaches_sink(source: &Source, method: Span, index: At) -> bool {
    if is_used_as_limit(source, method, index) {
        return true;
    }
    let Some(declared) = source.assignments(method).find(|assignment| assignment.holds(index)) else {
        return false;
    };
    source
        .uses(Span::new(declared.end, method.to), declared.name)
        .any(|next| {
            is_relation(source.text(next + 1))
                || is_relation(source.text(next - 1))
                || is_recorder(source.text(source.opener(next) - 1))
        })
}

pub fn find(source: &Source, frame: &Frame) -> Vec<Found> {
    let method = frame.body;
    if !is_wall_read(source, method) {
        return Vec::new();
    }
    let assignments: Vec<_> = source.assignments(method).collect();
    let walls: Vec<&str> = assignments
        .iter()
        .filter(|assignment| is_wall_read(source, assignment.value()))
        .map(|assignment| assignment.name)
        .collect();
    assignments
        .iter()
        .filter(|assignment| walls.contains(&assignment.name))
        .filter(|assignment| {
            let uses: Vec<At> = source
                .uses(Span::new(assignment.end, method.to), assignment.name)
                .collect();
            uses.iter().all(|index| is_elapsed(source, method, *index, &walls))
                && uses.iter().any(|index| reaches_sink(source, method, *index))
        })
        .map(|assignment| found(source.line(assignment.at), assignment.name))
        .collect()
}
