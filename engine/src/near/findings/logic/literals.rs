//! The value a literal has as its language writes it.

fn integer_value(text: &str) -> Option<f64> {
    let body = text.strip_suffix('l').unwrap_or(text);
    let (radix, digits) = if let Some(rest) = body.strip_prefix("0x") {
        (16, rest)
    } else if let Some(rest) = body.strip_prefix("0b") {
        (2, rest)
    } else if body.len() > 1 && body.starts_with("0o") {
        (8, &body[2..])
    } else if body.len() > 1 && body.starts_with('0') && body.bytes().all(|byte| (b'0'..=b'7').contains(&byte)) {
        (8, &body[1..])
    } else {
        (10, body)
    };
    let is_digits = !digits.is_empty()
        && digits
            .chars()
            .all(|digit| digit.is_digit(radix) && !digit.is_ascii_uppercase());
    if !is_digits {
        return None;
    }
    let value = u128::from_str_radix(digits, radix).unwrap_or(u128::MAX);
    Some(if value <= (1 << 53) - 1 { value as f64 } else { f64::NAN })
}

pub(crate) fn number_value(text: &str) -> f64 {
    let value = integer_value(text).unwrap_or_else(|| {
        let body = text.strip_suffix(['f', 'd']).unwrap_or(text);
        js_parse(body)
    });
    if text.ends_with('f') && f64::from(value as f32) != value {
        return f64::NAN;
    }
    value
}

/// `Number(text)` of JavaScript for the number literals that remain: decimal and radix forms.
pub(crate) fn js_parse(text: &str) -> f64 {
    let text = text.trim();
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0b", 2), ("0B", 2), ("0o", 8), ("0O", 8)] {
        if let Some(digits) = text.strip_prefix(prefix) {
            return u128::from_str_radix(digits, radix).map_or(f64::NAN, |value| value as f64);
        }
    }
    let is_decimal = text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || b".eE+-".contains(&byte));
    if is_decimal {
        text.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

/// The code of a character literal that holds one character and no escape.
pub(crate) fn plain_char(text: &str) -> Option<u32> {
    let mut characters = text.strip_prefix('\'')?.strip_suffix('\'')?.chars();
    match (characters.next(), characters.next()) {
        (Some(only), None) if only != '\\' && only != '\'' => Some(u32::from(only)),
        _ => None,
    }
}
