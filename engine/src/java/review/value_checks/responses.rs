//! `UncheckedResponseBody`, a response parsed before its status is read, and `NanOnlyGuard`, a parsed number of which
//! only `NaN` is refused.
use super::{Found, found};
use crate::java::review::source::{Assignment, At, Frame, Source, Span, is_relation};

fn is_json_parser(name: &str) -> bool {
    matches!(
        name,
        "readValue"
            | "readTree"
            | "fromJson"
            | "parseString"
            | "parseReader"
            | "decodeFromString"
            | "JSONObject"
            | "JSONArray"
            | "JsonParser"
            | "JsonPath"
    )
}

fn is_response(source: &Source, assignment: &Assignment) -> bool {
    let has = |wanted: &str| source.has_text(Span::new(assignment.at, assignment.end), |text| text == wanted);
    (has("BodyHandlers") && (has("send") || has("sendAsync"))) || (has("newCall") && has("execute"))
}

fn reads_body(source: &Source, index: At) -> bool {
    source.text(index + 1) == "." && source.text(index + 2) == "body"
}

fn is_parsed_directly(source: &Source, index: At) -> bool {
    source.callee(index).is_some_and(is_json_parser)
}

/// Whether the body read at `index` goes to a JSON parser, there or through the variable it is assigned to.
fn is_parsed(source: &Source, method: Span, index: At) -> bool {
    if is_parsed_directly(source, index) {
        return true;
    }
    let Some(alias) = source.assignments(method).find(|assignment| assignment.holds(index)) else {
        return false;
    };
    source.uses(Span::new(index, method.to), alias.name).any(|at| {
        matches!(source.text(at - 1), "(" | ",")
            && matches!(source.text(at + 1), ")" | ",")
            && is_parsed_directly(source, at)
    })
}

pub fn unchecked(source: &Source, frame: &Frame) -> Vec<Found> {
    let method = frame.body;
    source
        .assignments(method)
        .filter(|response| is_response(source, response))
        .filter_map(|response| {
            let first = source.uses(method, response.name).find(|index| {
                *index > response.end && reads_body(source, *index) && is_parsed(source, method, *index)
            })?;
            let checked = source
                .uses(Span::new(response.end, first), response.name)
                .any(|index| !reads_body(source, index));
            (!checked).then(|| found(source.line(first), response.name))
        })
        .collect()
}

fn is_number_type(text: &str) -> bool {
    matches!(text, "Double" | "Float")
}

fn is_parsed_number(source: &Source, value: Span) -> bool {
    // The value alone counts: what stands before it is not part of the call.
    let text = |index: At| if value.has(index) { source.text(index) } else { "" };
    (value.from..value.to).any(|index| {
        let dotted = text(index + 1) == "(" && text(index - 1) == ".";
        dotted
            && match text(index) {
                "parseDouble" | "parseFloat" | "valueOf" => is_number_type(text(index - 2)),
                "toDoubleOrNull" | "toFloatOrNull" => true,
                _ => false,
            }
    })
}

/// The variable that `Double.isNaN(x)` or `x.isNaN()` asks about.
fn nan_checked<'a>(source: &Source<'a>, index: At) -> Option<&'a str> {
    if source.text(index) != "isNaN" || source.text(index - 1) != "." {
        return None;
    }
    let asks_type = is_number_type(source.text(index - 2)) && source.text(index + 1) == "(";
    if asks_type && source.is_name(index + 2) {
        return Some(source.text(index + 2));
    }
    source.is_name(index - 2).then(|| source.text(index - 2))
}

pub fn nan_only(source: &Source, frame: &Frame) -> Vec<Found> {
    let method = frame.body;
    let mut checks = (method.from..method.to)
        .filter_map(|index| Some((index, nan_checked(source, index)?)))
        .peekable();
    let refuses_infinity = |text: &str| {
        matches!(
            text,
            "isFinite" | "isInfinite" | "POSITIVE_INFINITY" | "NEGATIVE_INFINITY" | "Infinity"
        )
    };
    if checks.peek().is_none() || source.has_text(method, refuses_infinity) {
        return Vec::new();
    }
    let parsed: Vec<&str> = source
        .assignments(method)
        .filter(|assignment| is_parsed_number(source, assignment.value()))
        .map(|assignment| assignment.name)
        .collect();
    checks
        .filter(|(_, name)| parsed.contains(name))
        .filter(|(_, name)| {
            !source
                .uses(method, name)
                .any(|index| is_relation(source.text(index + 1)) || is_relation(source.text(index - 1)))
        })
        .map(|(index, name)| found(source.line(index), name))
        .collect()
}
