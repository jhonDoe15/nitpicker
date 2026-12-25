//! `BigInt(text)` of a fixed-width literal: decimal with a sign, or `0x`, `0o`, `0b` digits; blank text is zero.
use num_bigint::BigInt;
use num_traits::Num;

/// JavaScript's WhiteSpace and LineTerminator: not every Unicode space (U+0085 is not one).
fn is_blank(character: char) -> bool {
    matches!(
        character,
        '\t' | '\u{b}' | '\u{c}' | ' ' | '\u{a0}' | '\u{feff}' | '\n' | '\r' | '\u{2028}' | '\u{2029}'
    ) || (character != '\u{85}' && character.is_whitespace() && !character.is_ascii())
}

pub fn value_of(text: &str) -> Option<BigInt> {
    let trimmed = text.trim_matches(is_blank);
    if trimmed.is_empty() {
        return Some(BigInt::from(0));
    }
    let prefixed = |prefix: &str| {
        trimmed
            .get(..2)
            .filter(|head| head.eq_ignore_ascii_case(prefix))
            .map(|_| &trimmed[2..])
    };
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = prefixed(prefix) {
            let valid = !digits.is_empty() && digits.chars().all(|digit| digit.is_digit(radix));
            return valid.then(|| BigInt::from_str_radix(digits, radix).ok()).flatten();
        }
    }
    let unsigned = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    let valid = !unsigned.is_empty() && unsigned.bytes().all(|byte| byte.is_ascii_digit());
    let magnitude: BigInt = valid.then(|| unsigned.parse().ok()).flatten()?;
    Some(if trimmed.starts_with('-') {
        -magnitude
    } else {
        magnitude
    })
}

#[cfg(test)]
mod tests {
    use super::value_of;
    use num_bigint::BigInt;

    #[test]
    fn reads_literals_as_big_int_does() {
        let read = |text: &str| value_of(text).map(|value| value.to_string());
        assert_eq!(read("42"), Some("42".into()));
        assert_eq!(read("-9223372036854775808"), Some("-9223372036854775808".into()));
        assert_eq!(read(" +7 "), Some("7".into()));
        assert_eq!(read(""), Some("0".into()));
        assert_eq!(read("0x7fffffff"), Some("2147483647".into()));
        assert_eq!(read("0B101"), Some("5".into()));
        assert_eq!(value_of("-0x10"), None);
        assert_eq!(value_of("1.5"), None);
        assert_eq!(value_of("1e3"), None);
        assert_eq!(value_of("0x"), None);
        assert_eq!(value_of("-"), None);
        assert_eq!(value_of("12_000"), None);
        assert_eq!(value_of("0o17"), Some(BigInt::from(15)));
        assert_eq!(value_of("\u{85}5"), None);
        assert_eq!(value_of("\u{2003}5\u{3000}"), Some(BigInt::from(5)));
    }
}
