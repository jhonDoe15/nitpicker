//! `$'…'` ANSI-C quoting, decoded as unbash's `decodeAnsiCQuoted` decodes it.

/// The decoded text of the ANSI-C quote whose text starts at `chars[start]` (after `$'`) and the index after its
/// closing `'`. `None` when it is not closed, holds a control character other than a line break or tab, or decodes to
/// a lone UTF-16 surrogate (a `\c` before a character past U+FFFF, a `\u`/`\U` surrogate code point).
pub(super) fn quoted(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut value = String::new();
    let mut at = start;
    loop {
        let c = *chars.get(at)?;
        if c == '\'' {
            return Some((value, at + 1));
        }
        if !super::quoted_plain(c) {
            return None;
        }
        at += 1;
        if c != '\\' || at == chars.len() {
            value.push(c);
            continue;
        }
        let escaped = chars[at];
        at += 1;
        match escaped {
            'a' => value.push('\x07'),
            'b' => value.push('\x08'),
            'e' | 'E' => value.push('\x1b'),
            'f' => value.push('\x0c'),
            'n' => value.push('\n'),
            'r' => value.push('\r'),
            't' => value.push('\t'),
            'v' => value.push('\x0b'),
            '\\' | '\'' | '"' | '?' => value.push(escaped),
            '\n' => {}
            'c' => at = control(chars, at, &mut value)?,
            'x' | 'u' | 'U' => at = code_point(chars, at, escaped, &mut value)?,
            '0'..='7' => {
                let digits = chars[at..]
                    .iter()
                    .take(2)
                    .take_while(|c| matches!(c, '0'..='7'))
                    .count();
                let text: String = chars[at - 1..at + digits].iter().collect();
                value.push(char::from(
                    u8::try_from(u32::from_str_radix(&text, 8).ok()? & 0xff).ok()?,
                ));
                at += digits;
            }
            _ if !super::quoted_plain(escaped) => return None,
            _ => value.extend(['\\', escaped]),
        }
    }
}

/// `\c` with its operand starting at `chars[at]`: the index after it.
fn control(chars: &[char], at: usize, value: &mut String) -> Option<usize> {
    let operand = chars.get(at).copied().unwrap_or('\'');
    if operand == '\'' {
        value.push_str("\\c");
        return Some(at);
    }
    if u32::from(operand) > 0xffff {
        return None;
    }
    if operand == '\\' {
        value.push('\x1c');
        if chars.get(at + 1) == Some(&'\\') {
            return Some(at + 2);
        }
        let Some(&next) = chars.get(at + 1) else {
            return Some(at + 1);
        };
        if !super::quoted_plain(next) || u32::from(next) > 0xffff {
            return None;
        }
        value.push(next);
        return Some(at + 2);
    }
    if !super::quoted_plain(operand) {
        return None;
    }
    let code = if operand == '?' { 127 } else { u32::from(operand) & 31 };
    value.push(char::from_u32(code)?);
    Some(at + 1)
}

/// `\x`, `\u` or `\U` with its hex digits starting at `chars[at]`: the index after them.
fn code_point(chars: &[char], at: usize, escaped: char, value: &mut String) -> Option<usize> {
    let most = match escaped {
        'x' => 2,
        'u' => 4,
        _ => 8,
    };
    let digits = chars[at..]
        .iter()
        .take(most)
        .take_while(|c| c.is_ascii_hexdigit())
        .count();
    if digits == 0 {
        value.extend(['\\', escaped]);
        return Some(at);
    }
    let text: String = chars[at..at + digits].iter().collect();
    let number = u32::from_str_radix(&text, 16).ok()?;
    match char::from_u32(number) {
        Some(c) => value.push(c),
        None if number > 0x10ffff => value.extend(chars[at - 2..at + digits].iter()),
        None => return None,
    }
    Some(at + digits)
}
