//! The values of Java and Kotlin literals, equal where JavaScript's strings and numbers are.

#[derive(Clone, Copy, Debug)]
pub enum Literal<'a> {
    Text(&'a str),
    Number(f64),
}

/// A literal as a key of a map: numbers by their value, whatever their notation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key<'a> {
    Text(&'a str),
    Number(u64),
}

const SMALL_COUNT: f64 = 10.0;
const MINIMUM_TEXT_LENGTH: usize = 3;

impl<'a> Literal<'a> {
    pub fn key(self) -> Key<'a> {
        match self {
            Literal::Text(text) => Key::Text(text),
            // Both zeros are written `0`.
            Literal::Number(value) => Key::Number((value + 0.0).to_bits()),
        }
    }

    /// Whether a value is too common to be a copy of a constant.
    pub fn is_trivial(self) -> bool {
        match self {
            Literal::Text(text) => {
                text.encode_utf16().take(MINIMUM_TEXT_LENGTH).count() < MINIMUM_TEXT_LENGTH
                    || text.chars().all(crate::java::tokens::is_space)
            }
            Literal::Number(value) => !value.is_finite() || (value.fract() == 0.0 && value.abs() <= SMALL_COUNT),
        }
    }
}

fn radix_value(digits: &str, radix: u32) -> Option<f64> {
    if digits.is_empty() || !digits.bytes().all(|digit| char::from(digit).is_digit(radix)) {
        return None;
    }
    u128::from_str_radix(digits, radix).ok().map(|value| value as f64)
}

fn digit_count(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// Whether a text is digits with an optional fraction and exponent.
fn is_decimal(text: &str) -> bool {
    let whole = digit_count(text);
    let mut rest = &text[whole..];
    if let Some(fraction) = rest.strip_prefix('.') {
        let length = digit_count(fraction);
        if whole + length == 0 {
            return false;
        }
        rest = &fraction[length..];
    } else if whole == 0 {
        return false;
    }
    let Some(exponent) = rest.strip_prefix(['e', 'E']) else {
        return rest.is_empty();
    };
    let digits = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
    !digits.is_empty() && digit_count(digits) == digits.len()
}

fn number_value(text: &str, kotlin: bool) -> Option<f64> {
    let plain = text.replace('_', "");
    let octal = plain.strip_prefix('0').filter(|_| !kotlin).and_then(|digits| {
        let digits = digits.strip_suffix(['l', 'L']).unwrap_or(digits);
        radix_value(digits, 8)
    });
    let prefixed = |prefix: [&str; 2], radix: u32| {
        let digits = plain
            .strip_prefix(prefix[0])
            .or_else(|| plain.strip_prefix(prefix[1]))?;
        radix_value(digits.trim_end_matches(['l', 'L', 'u', 'U']), radix)
    };
    octal
        .or_else(|| prefixed(["0x", "0X"], 16))
        .or_else(|| prefixed(["0b", "0B"], 2))
        .or_else(|| {
            let digits = plain.trim_end_matches(['l', 'L', 'f', 'F', 'd', 'D', 'u', 'U']);
            is_decimal(digits).then(|| digits.parse().ok()).flatten()
        })
}

fn text_value(text: &str, kotlin: bool) -> Option<Literal<'_>> {
    let mut inner = text.chars();
    let quoted = inner.next().is_some() && inner.next_back().is_some();
    let plain = quoted && !text.starts_with("\"\"\"") && !(kotlin && text.contains('$'));
    plain.then(|| Literal::Text(inner.as_str()))
}

/// The value of a token that is a string or a number; a text block and a Kotlin template have none.
pub fn token_value(text: &str, negated: bool, kotlin: bool) -> Option<Literal<'_>> {
    if text.starts_with('"') {
        return text_value(text, kotlin).filter(|_| !negated);
    }
    let digits = text.strip_prefix('.').unwrap_or(text);
    if !digits.starts_with(|first: char| first.is_ascii_digit()) {
        return None;
    }
    number_value(text, kotlin).map(|value| Literal::Number(if negated { -value } else { value }))
}

/// The value of an initializer that is one literal or a negated number.
pub fn initializer_value<'a>(texts: &[&'a str], kotlin: bool) -> Option<Literal<'a>> {
    match texts {
        [text] => token_value(text, false, kotlin),
        ["-", text] => token_value(text, true, kotlin),
        _ => None,
    }
}
