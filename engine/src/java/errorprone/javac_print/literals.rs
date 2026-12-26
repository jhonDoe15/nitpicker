//! Literals by their value, as javac prints them.
use crate::java::types::constant::{char_value, literal};
use std::fmt::Write as _;
use tree_sitter::Node;

/// A string as javac quotes it: the usual escapes, printable ASCII as is, every other UTF-16 unit as `\uXXXX`.
pub fn quoted(text: &str) -> String {
    let mut out = String::new();
    for unit in text.encode_utf16() {
        match unit {
            8 => out.push_str("\\b"),
            9 => out.push_str("\\t"),
            10 => out.push_str("\\n"),
            12 => out.push_str("\\f"),
            13 => out.push_str("\\r"),
            0x22 => out.push_str("\\\""),
            0x27 => out.push_str("\\'"),
            0x5c => out.push_str("\\\\"),
            0x20..=0x7e => out.push(unit as u8 as char),
            other => {
                let _ = write!(out, "\\u{other:04x}");
            }
        }
    }
    out
}

/// `Double.toString` and `Float.toString` as their documentation specifies them, from the shortest decimal.
fn java_real(shortest: String, two: String, two_fits: bool) -> String {
    let pick = if two_fits
        && shortest
            .split('e')
            .next()
            .is_some_and(|mantissa| !mantissa.contains('.'))
    {
        two
    } else {
        shortest
    };
    let (mantissa, exponent) = pick.split_once('e').unwrap_or((&pick, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    if digits == "0" {
        return "0.0".to_string();
    }
    if (-3..7).contains(&exponent) {
        if exponent < 0 {
            return format!("0.{}{digits}", "0".repeat((-exponent - 1) as usize));
        }
        let whole = exponent as usize + 1;
        let padded = format!("{digits:0<whole$}");
        let (head, tail) = padded.split_at(whole);
        return format!("{head}.{}", if tail.is_empty() { "0" } else { tail });
    }
    let (first, rest) = digits.split_at(1);
    format!("{first}.{}E{exponent}", if rest.is_empty() { "0" } else { rest })
}

pub fn real(image: &str) -> String {
    let lower: String = image.chars().filter(|c| *c != '_').collect::<String>().to_lowercase();
    let float = lower.ends_with('f');
    let body = lower.trim_end_matches(['f', 'd']);
    let hex = body.starts_with("0x");
    if float {
        let value = if hex {
            literal(image, false).real as f32
        } else {
            body.parse::<f32>().unwrap_or(0.0)
        };
        let two = format!("{value:.1e}");
        let fits = two.parse::<f32>().is_ok_and(|back| back == value);
        return format!("{}F", java_real(format!("{value:e}"), two, fits));
    }
    let value = if hex {
        literal(image, false).real
    } else {
        body.parse::<f64>().unwrap_or(0.0)
    };
    let two = format!("{value:.1e}");
    let fits = two.parse::<f64>().is_ok_and(|back| back == value);
    java_real(format!("{value:e}"), two, fits)
}

pub fn integer(image: &str) -> String {
    let value = literal(image, true);
    if value.long {
        format!("{}L", value.whole)
    } else {
        (value.whole as i32).to_string()
    }
}

/// `-` before a decimal integer literal, which javac's parser reads as one negative literal.
pub fn negative(node: Node) -> bool {
    let operator = node.child_by_field_name("operator").map(|operator| operator.kind());
    let operand = node.child_by_field_name("operand").map(|operand| operand.kind());
    operator == Some("-") && operand == Some("decimal_integer_literal")
}

pub fn character(image: &str) -> String {
    let inner = image.trim_start_matches('\'').trim_end_matches('\'');
    let value = match inner.strip_prefix("\\u") {
        Some(hex) => u32::from_str_radix(hex.trim_start_matches('u'), 16).ok(),
        None => char_value(image),
    };
    let unit = value.unwrap_or(0);
    let text = char::from_u32(unit).map_or_default(String::from);
    let shown = if text.is_empty() {
        format!("\\u{unit:04x}")
    } else {
        quoted(&text)
    };
    format!("'{shown}'")
}

/// A minus sign and the integer after it, which javac reads as one literal.
pub fn negated(operand: &str) -> String {
    let value = literal(operand, true);
    let whole = value.whole.wrapping_neg();
    if value.long {
        format!("{whole}L")
    } else {
        (whole as i32).to_string()
    }
}
