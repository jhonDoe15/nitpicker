use regex::Regex;
use std::sync::LazyLock;

/// Whether a number is one that javac reads. `negated` allows the lowest `int` and `long`, which need their sign.
pub fn is_number(text: &str, negated: bool) -> bool {
    static SHAPE: LazyLock<Regex> = LazyLock::new(|| {
        let whole = "0[xX][0-9a-fA-F_]+[lL]?|0[bB][01_]+[lL]?|[0-9][0-9_]*[lL]?";
        let hex = "0[xX](?:[0-9a-fA-F_]+\\.?[0-9a-fA-F_]*|\\.[0-9a-fA-F_]+)[pP][+-]?[0-9_]+[fFdD]?";
        let decimal = "[0-9][0-9_]*\\.?[0-9_]*([eE][+-]?[0-9_]+)?[fFdD]?|\\.[0-9][0-9_]*([eE][+-]?[0-9_]+)?[fFdD]?";
        Regex::new(&format!("^(?:(?P<whole>{whole})|{hex}|{decimal})$")).expect("pattern")
    });
    static LOOSE_LINE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("^0[bB]_|_(?:$|[^0-9_])|[.eE+-]_").expect("pattern"));
    static LOOSE_HEX_LINE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("^0[xX]_|_(?:$|[^0-9a-fA-F_])|[.pP+-]_|[pP].*_[fFdD]$").expect("pattern"));
    let Some(shape) = SHAPE.captures(text) else {
        return false;
    };
    let is_hex = text.starts_with("0x") || text.starts_with("0X");
    let loose_line = if is_hex { &LOOSE_HEX_LINE } else { &LOOSE_LINE };
    if text.contains('_') && loose_line.is_match(text) {
        return false;
    }
    if shape.name("whole").is_some() {
        return is_whole_in_range(&text.replace('_', ""), negated);
    }
    let text = text.replace('_', "");
    if is_hex {
        is_hex_surely_in_range(&text)
    } else {
        is_decimal_in_range(&text)
    }
}

fn is_whole_in_range(text: &str, negated: bool) -> bool {
    let is_long = text.ends_with(['l', 'L']);
    let digits = text.trim_end_matches(['l', 'L']);
    let bits = if is_long { 64 } else { 32 };
    let lower = digits.to_ascii_lowercase();
    let (radix, digits) = match lower.as_bytes() {
        [b'0', b'x', ..] => (16, &lower[2..]),
        [b'0', b'b', ..] => (2, &lower[2..]),
        [b'0', _, ..] => (8, &lower[1..]),
        _ => (10, &lower[..]),
    };
    let limit = match radix {
        10 => (1u128 << (bits - 1)) - u128::from(!negated),
        _ => (1u128 << bits) - 1,
    };
    u128::from_str_radix(digits, radix).is_ok_and(|value| value <= limit)
}

/// Whether a hexadecimal number with an exponent is far from the ends of the range, or is a `double` as Java writes it.
fn is_hex_surely_in_range(text: &str) -> bool {
    static AS_WRITTEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^0[xX]1\.[0-9a-fA-F]{1,13}[pP]([+-]?[0-9]{1,4})[dD]?$").expect("pattern"));
    let exponent = |digits: &str| digits.parse::<i32>().ok();
    if let Some(power) = AS_WRITTEN.captures(text).and_then(|found| exponent(&found[1])) {
        return (-1022..=1023).contains(&power);
    }
    let Some((digits, power)) = text.split_once(['p', 'P']) else {
        return false;
    };
    let power = exponent(power.trim_end_matches(['f', 'F', 'd', 'D']));
    digits.len() <= 20 && power.is_some_and(|power| (-60..=60).contains(&power))
}

fn is_decimal_in_range(text: &str) -> bool {
    let digits = text.trim_end_matches(['f', 'F', 'd', 'D']);
    let is_zero = !digits
        .split(['e', 'E'])
        .next()
        .unwrap_or("")
        .contains(|digit| matches!(digit, '1'..='9'));
    let is_kept = |is_finite: bool, is_nothing: bool| is_finite && (is_zero || !is_nothing);
    if text.ends_with(['f', 'F']) {
        return digits
            .parse::<f32>()
            .is_ok_and(|value| is_kept(value.is_finite(), value == 0.0));
    }
    digits
        .parse::<f64>()
        .is_ok_and(|value| is_kept(value.is_finite(), value == 0.0))
}

/// The length of an escape behind its backslash; nothing when javac has none like it.
fn escape(rest: &str, is_block: bool) -> Option<usize> {
    let bytes = rest.as_bytes();
    match bytes.first()? {
        b'b' | b't' | b'n' | b'f' | b'r' | b's' | b'"' | b'\'' | b'\\' => Some(1),
        b'0'..=b'7' => {
            let most = if bytes[0] <= b'3' { 3 } else { 2 };
            Some(
                bytes
                    .iter()
                    .take(most)
                    .take_while(|digit| (b'0'..=b'7').contains(digit))
                    .count(),
            )
        }
        b'u' => {
            let marks = bytes.iter().take_while(|mark| **mark == b'u').count();
            let digits = bytes.get(marks..marks + 4)?;
            digits.iter().all(u8::is_ascii_hexdigit).then_some(marks + 4)
        }
        b'\n' if is_block => Some(1),
        b'\r' if is_block => Some(if bytes.get(1) == Some(&b'\n') { 2 } else { 1 }),
        _ => None,
    }
}

/// Whether a string, text block or character is one that javac reads.
pub fn is_quoted(text: &str) -> bool {
    let is_block = text.starts_with("\"\"\"");
    let quotes = if is_block { 3 } else { 1 };
    let content = &text[quotes..text.len() - quotes];
    if is_block
        && !content
            .trim_start_matches([' ', '\t', '\u{c}'])
            .starts_with(['\n', '\r'])
    {
        return false;
    }
    let (mut at, mut units) = (0, 0);
    while let Some(sign) = content[at..].chars().next() {
        at += sign.len_utf8();
        units += sign.len_utf16();
        if sign == '\\' {
            let Some(length) = escape(&content[at..], is_block) else {
                return false;
            };
            at += length;
        }
    }
    !text.starts_with('\'') || units == 1
}

/// Whether each Unicode escape is one, and none stands for a sign that ends a line, a comment or a literal, or that
/// starts an escape: javac reads such a sign as if it was written.
pub fn has_plain_escapes(text: &str) -> bool {
    let mut rest = text;
    while let Some(at) = rest.find('\\') {
        let behind = &rest[at + 1..];
        if !behind.starts_with('u') {
            rest = behind.strip_prefix('\\').unwrap_or(behind);
            continue;
        }
        let digits = behind.trim_start_matches('u');
        let code = digits
            .get(..4)
            .filter(|code| code.bytes().all(|digit| digit.is_ascii_hexdigit()));
        let sign = code.and_then(|code| u32::from_str_radix(code, 16).ok());
        if sign.is_none_or(|sign| [0x0a, 0x0d, 0x22, 0x27, 0x2a, 0x2f, 0x5c].contains(&sign)) {
            return false;
        }
        rest = &digits[4..];
    }
    true
}
