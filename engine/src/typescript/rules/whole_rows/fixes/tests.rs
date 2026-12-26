//! `test-rewrite`: which way a comparison of a found row with `null`, or of a count with `0` or `1`, tests existence.
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::syntax::unwrapped;
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    Present,
    Absent,
}

fn side_of<'v>(binary: Node<'v>, operand: Node<'v>) -> Option<Node<'v>> {
    if binary.node("left") == Some(operand) {
        binary.node("right")
    } else {
        binary.node("left")
    }
}

fn operator(binary: Node) -> String {
    binary.text("operator").map_or_default(Cow::into_owned)
}

/// `nullPolarity`.
pub fn null_polarity(binary: Node, operand: Node) -> Option<Polarity> {
    let other = unwrapped(side_of(binary, operand)?);
    let operator = operator(binary);
    let strict = operator.len() == 3;
    let is_null = other.is("Literal") && other.text("raw").as_deref() == Some("null");
    let is_undefined = other.is("Identifier") && other.name().as_deref() == Some("undefined");
    if !(is_null || (is_undefined && !strict)) {
        return None;
    }
    match operator.as_str() {
        "!==" | "!=" => Some(Polarity::Present),
        "===" | "==" => Some(Polarity::Absent),
        _ => None,
    }
}

/// `countPolarity`.
pub fn count_polarity(binary: Node, operand: Node) -> Option<Polarity> {
    let other = unwrapped(side_of(binary, operand)?);
    let written = operator(binary);
    let operator = if binary.node("left") == Some(operand) {
        written.as_str()
    } else {
        match written.as_str() {
            ">" => "<",
            "<" => ">",
            ">=" => "<=",
            "<=" => ">=",
            other => other,
        }
    };
    let (polarity, bound) = match operator {
        ">" | "!==" | "!=" => (Polarity::Present, 0.0),
        ">=" => (Polarity::Present, 1.0),
        "<" => (Polarity::Absent, 1.0),
        "<=" | "===" | "==" => (Polarity::Absent, 0.0),
        _ => return None,
    };
    let literal = if other.is("Literal") {
        other.get("value")
    } else {
        Value::Null
    };
    matches!(literal, Value::Number(number) if number == bound).then_some(polarity)
}

pub fn negated(text: &str) -> String {
    format!("!{text}")
}
