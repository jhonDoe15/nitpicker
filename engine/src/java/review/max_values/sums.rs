//! The sums and products that overflow when one operand holds the largest number.
use super::bounds::{is_comparison, joins_text, span_back, span_forward, used_as_bound, used_later};
use super::carriers::{Carriers, NumberKind};
use super::values::{Place, accessor_name, lookup, reference_at, value_kind};
use crate::java::review::source::{At, Frame, Source, Span};
use crate::java::tokens::Kind;

pub struct Sum {
    pub line: u32,
    pub name: String,
    pub kind: NumberKind,
    pub text: String,
}

struct Operand {
    name: String,
    kind: NumberKind,
    other: Span,
}

const ADDITIVE: [&str; 2] = ["+", "-"];
const FACTORS: [&str; 5] = ["+", "-", "*", "/", "%"];

fn is_clamp(text: &str) -> bool {
    matches!(
        text,
        "min" | "max" | "minOf" | "maxOf" | "coerceAtMost" | "coerceIn" | "addExact" | "multiplyExact"
    )
}

fn is_widened(source: &Source, span: Span) -> bool {
    let tokens = source.slice(span);
    let cast = matches!(tokens, [open, kind, close, ..]
        if open.text == "(" && matches!(kind.text, "long" | "Long") && close.text == ")");
    cast || tokens
        .iter()
        .any(|token| token.text == "toLong" || (token.kind == Kind::Number && token.text.ends_with(['l', 'L'])))
}

/// Whether the value assigned at `from` goes through a call that keeps it in range.
fn is_clamped_value(source: &Source, from: At) -> bool {
    (from..source.len())
        .take_while(|index| source.text(*index) != ";" && (*index == from || !source.starts_line(*index)))
        .any(|index| is_clamp(source.text(index)))
}

/// Whether what stands at `start` to `end` is compared with the largest number or with a difference.
fn is_bound_compared(carriers: &Carriers, place: &Place, start: At, end: At) -> bool {
    let source = place.source;
    let side = if is_comparison(source.text(end + 1)) {
        span_forward(source, end + 2, &[])
    } else if is_comparison(source.text(start - 1)) {
        span_back(source, start - 2, &[])
    } else {
        return false;
    };
    source.has_text(side, |text| text == "-") || value_kind(carriers, place, side).is_some()
}

fn is_guarded_at(carriers: &Carriers, place: &Place, index: At, name: &str) -> bool {
    let source = place.source;
    let text = source.text(index);
    let end = if text == name {
        index
    } else if source.text(index + 1) == "(" && source.text(index + 2) == ")" && accessor_name(text) == name {
        index + 2
    } else {
        return false;
    };
    let open = source.opener(index);
    (open >= 0 && is_clamp(source.text(open - 1)))
        || (source.text(index + 1) == "=" && is_clamped_value(source, index + 2))
        || is_bound_compared(carriers, place, source.chain_start(index), end)
}

fn operand(carriers: &Carriers, place: &Place, span: Span, other: Span) -> Option<Operand> {
    let reference = reference_at(place.source, span.from).filter(|reference| reference.end == span.to)?;
    Some(Operand {
        kind: lookup(carriers, place, &reference)?,
        name: reference.name.into_owned(),
        other,
    })
}

fn first_operand(carriers: &Carriers, place: &Place, left: Span, right: Span) -> Option<Operand> {
    operand(carriers, place, left, right).or_else(|| operand(carriers, place, right, left))
}

/// Whether the other operand makes the sum a `long`, or a check before the sum rules the largest number out.
fn is_safe(carriers: &Carriers, place: &Place, frame: &Frame, operand: &Operand, before: At) -> bool {
    (operand.kind == NumberKind::Int && is_widened(place.source, operand.other))
        || (frame.open..before).any(|index| is_guarded_at(carriers, place, index, &operand.name))
}

fn is_reported(source: &Source, frame: &Frame, expression: Span) -> bool {
    let stored = expression.from - 2;
    used_as_bound(source, expression)
        || (source.text(expression.from - 1) == "="
            && source.is_name(stored)
            && used_later(source, source.text(stored), Span::new(expression.to, frame.body.to)))
}

fn text(source: &Source, span: Span) -> String {
    source.joined(span).replace(',', ", ")
}

fn simple_sum(carriers: &Carriers, place: &Place, frame: &Frame, index: At) -> Option<(Operand, String)> {
    let source = place.source;
    let operator = source.text(index);
    let additive = operator == "+";
    let whole = Span::new(
        span_back(source, index - 1, &[]).from,
        span_forward(source, index + 1, &[]).to,
    );
    if additive && joins_text(source, whole) {
        return None;
    }
    let left = span_back(source, index - 1, if additive { &[] } else { &ADDITIVE });
    let right = span_forward(source, index + 1, if additive { &ADDITIVE } else { &FACTORS });
    let found = first_operand(carriers, place, left, right)?;
    if is_safe(carriers, place, frame, &found, whole.from) || !is_reported(source, frame, whole) {
        return None;
    }
    Some((
        found,
        format!("{} {operator} {}", text(source, left), text(source, right)),
    ))
}

fn assigned_sum(carriers: &Carriers, place: &Place, frame: &Frame, index: At) -> Option<(Operand, String)> {
    let source = place.source;
    if !source.is_name(index - 1) {
        return None;
    }
    let left = span_back(source, index - 1, &[]);
    let right = span_forward(source, index + 1, &[]);
    let mut found = first_operand(carriers, place, left, right)?;
    found.other = right;
    if joins_text(source, right)
        || is_safe(carriers, place, frame, &found, left.from)
        || !used_later(source, source.text(index - 1), Span::new(right.to, frame.body.to))
    {
        return None;
    }
    let shown = format!("{} {} {}", text(source, left), source.text(index), text(source, right));
    Some((found, shown))
}

fn is_binary(source: &Source, index: At) -> bool {
    source.is_name(index - 1) || source.is(index - 1, Kind::Number) || matches!(source.text(index - 1), ")" | "]")
}

pub fn find(carriers: &Carriers, source: &Source, file: usize) -> Vec<Sum> {
    (0..source.len())
        .filter_map(|index| {
            let read = match source.text(index) {
                "+" | "*" if is_binary(source, index) => simple_sum,
                "+=" | "*=" => assigned_sum,
                _ => return None,
            };
            let frame = source.frame_at(index)?;
            let place = Place {
                source,
                file,
                frame: Some(frame),
            };
            let (operand, text) = read(carriers, &place, &source.frames[frame], index)?;
            Some(Sum {
                line: source.line(index),
                name: operand.name,
                kind: operand.kind,
                text,
            })
        })
        .collect()
}
