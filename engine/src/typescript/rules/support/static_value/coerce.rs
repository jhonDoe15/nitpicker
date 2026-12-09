//! The JavaScript coercions `getStaticValue` relies on when it runs an operator on the values it found.
use super::Js;
use crate::typescript::rules::writes::syntax::js_number;

fn is_js_space(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}')
        || matches!(character, '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

fn radix_number(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() || !digits.chars().all(|digit| digit.is_digit(radix)) {
        return f64::NAN;
    }
    digits.chars().fold(0.0, |total, digit| total * f64::from(radix) + f64::from(digit.to_digit(radix).unwrap_or(0)))
}

fn is_decimal(text: &str) -> bool {
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let mantissa_ok = digits(whole) && digits(fraction) && !(whole.is_empty() && fraction.is_empty());
    let exponent_ok = exponent.is_none_or(|exponent| {
        let unsigned = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        !unsigned.is_empty() && digits(unsigned)
    });
    mantissa_ok && exponent_ok
}

/// `Number(text)`: StringToNumber.
pub fn string_number(text: &str) -> f64 {
    let trimmed = text.trim_matches(is_js_space);
    if trimmed.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = trimmed.strip_prefix(prefix) {
            return radix_number(digits, radix);
        }
    }
    let (negative, unsigned) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    let magnitude = if unsigned == "Infinity" {
        f64::INFINITY
    } else if is_decimal(unsigned) {
        unsigned.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    };
    if negative { -magnitude } else { magnitude }
}

/// `ToPrimitive` with no hint, for the values that are objects; `None` when it is not known.
pub fn primitive(value: &Js) -> Option<Js> {
    match value {
        Js::Array(_) | Js::Object(_) | Js::Function(_) | Js::Regex(_) => Some(Js::Str(string_of(value)?)),
        other => Some(other.clone()),
    }
}

/// `String(value)`.
pub fn string_of(value: &Js) -> Option<String> {
    Some(match value {
        Js::Undefined => "undefined".to_string(),
        Js::Null => "null".to_string(),
        Js::Bool(flag) => flag.to_string(),
        Js::Num(number) => js_number(*number),
        Js::Str(text) => text.clone(),
        Js::Array(items) => {
            let parts: Option<Vec<String>> = items.iter().map(|item| match item {
                Js::Undefined | Js::Null => Some(String::new()),
                other => string_of(other),
            }).collect();
            parts?.join(",")
        }
        Js::Object(_) => "[object Object]".to_string(),
        Js::Function(name) => format!("function {name}() {{ [native code] }}"),
        Js::Regex(raw) => raw.clone(),
    })
}

/// `Number(value)`.
pub fn number_of(value: &Js) -> Option<f64> {
    Some(match primitive(value)? {
        Js::Undefined => f64::NAN,
        Js::Null => 0.0,
        Js::Bool(flag) => f64::from(u8::from(flag)),
        Js::Num(number) => number,
        Js::Str(text) => string_number(&text),
        _ => return None,
    })
}

pub fn truthy(value: &Js) -> bool {
    match value {
        Js::Undefined | Js::Null => false,
        Js::Bool(flag) => *flag,
        Js::Num(number) => *number != 0.0 && !number.is_nan(),
        Js::Str(text) => !text.is_empty(),
        _ => true,
    }
}

/// `ToInt32`.
pub fn int32(number: f64) -> i32 {
    if !number.is_finite() {
        return 0;
    }
    let wrapped = number.trunc().rem_euclid(4_294_967_296.0);
    (wrapped as u64 as u32) as i32
}

pub fn type_of(value: &Js) -> &'static str {
    match value {
        Js::Undefined => "undefined",
        Js::Null | Js::Array(_) | Js::Object(_) | Js::Regex(_) => "object",
        Js::Bool(_) => "boolean",
        Js::Num(_) => "number",
        Js::Str(_) => "string",
        Js::Function(_) => "function",
    }
}

/// `===` on primitives; `None` for two objects, whose identity is not tracked.
pub fn strictly_equal(left: &Js, right: &Js) -> Option<bool> {
    let object = |value: &Js| matches!(value, Js::Array(_) | Js::Object(_) | Js::Function(_) | Js::Regex(_));
    if object(left) && object(right) {
        return None;
    }
    Some(match (left, right) {
        (Js::Undefined, Js::Undefined) | (Js::Null, Js::Null) => true,
        (Js::Bool(one), Js::Bool(other)) => one == other,
        (Js::Num(one), Js::Num(other)) => one == other,
        (Js::Str(one), Js::Str(other)) => one == other,
        _ => false,
    })
}

/// `==`: IsLooselyEqual.
pub fn loosely_equal(left: &Js, right: &Js) -> Option<bool> {
    let nullish = |value: &Js| matches!(value, Js::Undefined | Js::Null);
    if nullish(left) || nullish(right) {
        return Some(nullish(left) && nullish(right));
    }
    let object = |value: &Js| matches!(value, Js::Array(_) | Js::Object(_) | Js::Function(_) | Js::Regex(_));
    match (left, right) {
        _ if object(left) && object(right) => None,
        _ if object(left) => loosely_equal(&primitive(left)?, right),
        _ if object(right) => loosely_equal(left, &primitive(right)?),
        (Js::Str(one), Js::Str(other)) => Some(one == other),
        _ => Some(number_of(left)? == number_of(right)?),
    }
}

/// `<` with the operands in order: `None` when the answer is `undefined` (a NaN on either side).
pub fn less_than(left: &Js, right: &Js) -> Option<Option<bool>> {
    let (left, right) = (primitive(left)?, primitive(right)?);
    if let (Js::Str(one), Js::Str(other)) = (&left, &right) {
        return Some(Some(one.encode_utf16().lt(other.encode_utf16())));
    }
    let (one, other) = (number_of(&left)?, number_of(&right)?);
    Some(if one.is_nan() || other.is_nan() { None } else { Some(one < other) })
}
