//! `getStringValueRange` of the plugin: the text of a string literal that writes a range of its value, read token by
//! token as its own string tokenizer reads it, where an escape is one token however many characters it writes.
use crate::typescript::rules::support::view::Node;

/// One token: its byte range in the file and how many UTF-16 units of the value it writes.
struct Token {
    start: u32,
    end: u32,
    units: u32,
}

/// The tokens of the text between a literal's quotes; `None` where the tokenizer throws.
fn tokens(text: &str, from: u32, to: u32) -> Option<Vec<Token>> {
    let raw = &text[from as usize..to as usize];
    let characters: Vec<(usize, char)> = raw.char_indices().collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < characters.len() {
        let (start, character) = characters[index];
        index += 1;
        let units = match character {
            '\\' => escape(&characters, &mut index)?,
            '\r' | '\n' | '\u{2028}' | '\u{2029}' => return None,
            other => other.len_utf16() as u32,
        };
        let end = characters.get(index).map_or(raw.len(), |(at, _)| *at);
        found.push(Token {
            start: from + start as u32,
            end: from + end as u32,
            units,
        });
    }
    Some(found)
}

/// Reads the escape after a backslash and gives the UTF-16 length of what it writes.
fn escape(characters: &[(usize, char)], index: &mut usize) -> Option<u32> {
    let (_, character) = *characters.get(*index)?;
    *index += 1;
    let next = |at: usize| characters.get(at).map(|(_, character)| *character);
    Some(match character {
        'n' | 'r' | 't' | 'b' | 'v' | 'f' => 1,
        '\r' => {
            if next(*index) == Some('\n') {
                *index += 1;
            }
            0
        }
        '\n' => 0,
        'x' => {
            hex(characters, index, 2)?;
            1
        }
        'u' if next(*index) == Some('{') => {
            *index += 1;
            let close = (*index..characters.len()).find(|at| characters[*at].1 == '}')?;
            let code = hex(characters, index, close - *index)?;
            *index += 1;
            if code > 0x10ffff {
                return None;
            }
            char::from_u32(code).map_or(1, |decoded| decoded.len_utf16() as u32)
        }
        'u' => {
            hex(characters, index, 4)?;
            1
        }
        '0'..='7' => {
            let digits: String = characters[*index - 1..]
                .iter()
                .take(3)
                .map(|(_, digit)| *digit)
                .take_while(|digit| ('0'..='7').contains(digit))
                .collect();
            let digits = if u32::from_str_radix(&digits, 8).ok()? > 255 {
                &digits[..digits.len() - 1]
            } else {
                &digits[..]
            };
            *index += digits.len() - 1;
            1
        }
        other => other.len_utf16() as u32,
    })
}

fn hex(characters: &[(usize, char)], index: &mut usize, length: usize) -> Option<u32> {
    let mut total: u32 = 0;
    for _ in 0..length {
        let digit = characters.get(*index)?.1.to_digit(16)?;
        total = total.checked_mul(16)?.checked_add(digit)?;
        *index += 1;
    }
    Some(total)
}

/// The bytes of the file that write units `start..end` of the literal's value of `length` units.
pub fn value_range(text: &str, literal: Node, length: u32, start: u32, end: u32) -> Option<(u32, u32)> {
    if length < end {
        return None;
    }
    let mut at = 0;
    let mut low = None;
    for token in tokens(text, literal.start() + 1, literal.end() - 1)? {
        let after = at + token.units;
        if low.is_none() && at <= start && start < after {
            low = Some(token.start);
        }
        if let Some(low) = low
            && at < end
            && end <= after
        {
            return Some((low, token.end));
        }
        at = after;
    }
    None
}
