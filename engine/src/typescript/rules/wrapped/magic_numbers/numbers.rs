//! Numeric literal values as the ESLint rule compares them: a JS number, or a bigint kept as its decimal digits.
use crate::typescript::rules::support::view::{Node, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Number {
    Float(f64),
    /// Negative, and the digits without leading zeros; zero is never negative.
    Big(bool, String),
}

const MAX_ARRAY_LENGTH: f64 = 4_294_967_295.0;

fn big(negative: bool, digits: &str) -> Number {
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        Number::Big(false, "0".into())
    } else {
        Number::Big(negative, digits.into())
    }
}

impl Number {
    pub fn negated(&self) -> Number {
        match self {
            Number::Float(value) => Number::Float(-value),
            Number::Big(negative, digits) => big(!negative, digits),
        }
    }

    /// `BigInt(x.slice(0, -1))` of an ignore entry such as `"-12n"`, or the number itself.
    pub fn of_option(value: &serde_json::Value) -> Option<Number> {
        match value {
            serde_json::Value::Number(number) => number.as_f64().map(Number::Float),
            serde_json::Value::String(text) => {
                let text = text.strip_suffix('n')?;
                let (negative, digits) = match text.as_bytes().first() {
                    Some(b'-') => (true, &text[1..]),
                    Some(b'+') => (false, &text[1..]),
                    _ => (false, text),
                };
                digits
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
                    .then(|| big(negative, digits))
            }
            _ => None,
        }
    }

    /// The value of a numeric `Literal`, or `None` for any other node.
    pub fn of_literal(node: Node) -> Option<Number> {
        if !node.is("Literal") {
            return None;
        }
        if let Some(digits) = node.text("bigint") {
            return Some(big(false, &digits));
        }
        match node.get("value") {
            Value::Number(value) => Some(Number::Float(value)),
            _ => None,
        }
    }

    /// `Number.isInteger(value) || typeof value === 'bigint'`, at least 0 and below the longest array.
    pub fn is_array_index(&self) -> bool {
        match self {
            Number::Float(value) => {
                value.fract() == 0.0 && value.is_finite() && *value >= 0.0 && *value < MAX_ARRAY_LENGTH
            }
            Number::Big(negative, digits) => {
                !negative && digits.parse::<f64>().is_ok_and(|value| value < MAX_ARRAY_LENGTH)
            }
        }
    }
}
