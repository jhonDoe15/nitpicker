//! `NegativeCountArgument`: `text.repeat(width - text.length())` and its kind, which throw when the right side is
//! larger.
use super::Found;
use crate::java::review::source::{Assignment, At, Frame, Source, Span, is_relation};
use crate::java::tokens::Kind;
use serde_json::json;

/// `left - right`, given directly or through a variable.
struct Subtraction<'a> {
    left: Span,
    right: Span,
    variable: Option<&'a str>,
}

/// The parenthesis after a call whose argument is a count.
fn sink_open(source: &Source, index: At) -> Option<At> {
    let (text, after) = (source.text(index), source.text(index + 1));
    let takes_count = if source.text(index - 1) == "." {
        matches!(text, "repeat" | "take" | "takeLast" | "drop" | "dropLast" | "copyOf")
    } else {
        matches!(text, "ArrayList" | "List")
    };
    if after == "(" && takes_count {
        return Some(index + 1);
    }
    if text != "ArrayList" || after != "<" {
        return None;
    }
    let open = source.find(index + 1, |text| text == ">").map_or(0, |close| close + 1);
    (source.text(open) == "(").then_some(open)
}

fn count_argument(source: &Source, name: &str, open: At) -> Option<Span> {
    let parts = source.split(Span::new(open + 1, source.partner(open)));
    if name == "copyOf" {
        return parts.get(1).copied();
    }
    match parts[..] {
        [only] => Some(only),
        _ => None,
    }
}

fn is_minus(source: &Source, index: At) -> bool {
    source.text(index) == "-" && (!source.is(index - 1, Kind::Operator) || matches!(source.text(index - 1), ")" | "]"))
}

fn subtraction_in(source: &Source, span: Span) -> Option<Subtraction<'static>> {
    let minus = source
        .top_level(span)
        .filter(|index| *index > span.from && is_minus(source, *index))
        .find(|index| !(source.is(index + 1, Kind::Number) && index + 2 >= span.to))?;
    Some(Subtraction {
        left: Span::new(span.from, minus),
        right: Span::new(minus + 1, span.to),
        variable: None,
    })
}

/// The one place in a method that gives a variable its value.
fn only_assignment<'a>(source: &Source<'a>, method: Span, name: &str) -> Option<Assignment<'a>> {
    let mut own = source.assignments(method).filter(|assignment| assignment.name == name);
    let only = own.next()?;
    own.next().is_none().then_some(only)
}

fn resolve<'a>(source: &Source<'a>, method: Span, argument: Span) -> Option<Subtraction<'a>> {
    if let Some(direct) = subtraction_in(source, argument) {
        return Some(direct);
    }
    if argument.len() != 1 || !source.is_name(argument.from) {
        return None;
    }
    let name = source.text(argument.from);
    let value = only_assignment(source, method, name)?.value();
    Some(Subtraction {
        variable: Some(name),
        ..subtraction_in(source, value)?
    })
}

/// Whether a span is a variable that starts at 0 and is counted up.
fn is_counter(source: &Source, method: Span, span: Span) -> bool {
    if span.len() != 1 || !source.is_name(span.from) {
        return false;
    }
    let name = source.text(span.from);
    only_assignment(source, method, name).is_some_and(|only| source.joined(only.value()) == "0")
        && source
            .uses(method, name)
            .any(|index| matches!(source.text(index + 1), "++" | "+="))
}

fn is_largest(source: &Source, span: Span) -> bool {
    let text = source.joined(span).to_lowercase();
    ["max", "largest", "longest", "lengths"]
        .iter()
        .any(|word| text.contains(word))
}

/// The statement of the call, and the conditions before it in the method.
fn guard_windows(source: &Source, method: Span, sink: At) -> Vec<Span> {
    let start = (method.from..sink)
        .rev()
        .find(|index| matches!(source.text(*index), ";" | "{" | "}"))
        .map_or(method.from, |index| index + 1);
    let conditions = (method.from..sink)
        .filter(|index| matches!(source.text(*index), "if" | "while"))
        .map(|index| {
            let end = (index + 1..sink).find(|at| matches!(source.text(*at), "{" | ";"));
            Span::new(index, end.unwrap_or(sink))
        });
    std::iter::once(Span::new(start, sink)).chain(conditions).collect()
}

fn has_guard(source: &Source, method: Span, sink: At, found: &Subtraction) -> bool {
    let (left, right) = (source.joined(found.left), source.joined(found.right));
    guard_windows(source, method, sink).into_iter().any(|window| {
        source.has_text(window, is_relation) && {
            let text = source.joined(window);
            (text.contains(&left) && text.contains(&right)) || found.variable.is_some_and(|name| text.contains(name))
        }
    })
}

fn find_at(source: &Source, method: Span, sink: At) -> Option<Found> {
    let name = source.text(sink);
    let argument = count_argument(source, name, sink_open(source, sink)?)?;
    let found = resolve(source, method, argument)?;
    let clamped = source.has_text(argument, |text| {
        matches!(text, "max" | "coerceAtLeast" | "maxOf" | "coerceIn" | "abs")
    });
    let safe = clamped
        || is_largest(source, found.left)
        || is_counter(source, method, found.right)
        || has_guard(source, method, sink, &found);
    let text = source.joined(Span::new(found.left.from, found.right.to));
    (!safe).then(|| Found {
        line: source.line(sink),
        name: name.to_string(),
        more: json!({ "text": text }),
    })
}

pub fn find(source: &Source, frame: &Frame) -> Vec<Found> {
    (frame.body.from..frame.body.to)
        .filter_map(|index| find_at(source, frame.body, index))
        .collect()
}
