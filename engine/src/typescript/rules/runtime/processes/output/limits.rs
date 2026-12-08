//! The `maxBuffer` of a call of `no-buffered-growing-output.mts`.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::calls::option_lookup::{option_value, OptionLookup};
use crate::typescript::rules::support::view::Node;

/// What the options say about the size of the buffer.
pub enum Limit {
    /// Not known, so the call is left alone.
    Unknown,
    /// No limit.
    Unbounded,
    /// The default of the function.
    Default,
    /// A size, as text.
    Sized(String),
}

/// `number.toLocaleString('en-US')` for a positive number: grouped, with at most three fraction digits.
fn locale_text(number: f64) -> String {
    let shortest = number.to_string();
    let (whole, fraction) = shortest.split_once('.').unwrap_or((&shortest, ""));
    let mut digits: Vec<u8> = whole.bytes().map(|digit| digit - b'0').collect();
    let mut kept: Vec<u8> = fraction.bytes().take(3).map(|digit| digit - b'0').collect();
    if fraction.as_bytes().get(3).is_some_and(|digit| *digit >= b'5') {
        let mut carry = true;
        for digit in kept.iter_mut().rev().chain(digits.iter_mut().rev()) {
            if !carry {
                break;
            }
            *digit += 1;
            carry = *digit == 10;
            if carry {
                *digit = 0;
            }
        }
        if carry {
            digits.insert(0, 1);
        }
    }
    while kept.last() == Some(&0) {
        kept.pop();
    }
    let mut text = String::new();
    for (index, digit) in digits.iter().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            text.push(',');
        }
        text.push(char::from(b'0' + digit));
    }
    if !kept.is_empty() {
        text.push('.');
        text.extend(kept.iter().map(|digit| char::from(b'0' + digit)));
    }
    text
}

/// `limitOf`.
pub fn limit_of<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>) -> Limit {
    let OptionLookup::Known(value) = option_value(env, options, "maxBuffer") else { return Limit::Unknown };
    let Some(value) = value else { return Limit::Default };
    match env.constant_number(env.resolve_constant(Some(value))) {
        None => Limit::Unknown,
        Some(size) if size <= 0.0 => Limit::Unknown,
        Some(size) if size.is_finite() => Limit::Sized(format!("{} bytes", locale_text(size))),
        Some(_) => Limit::Unbounded,
    }
}
