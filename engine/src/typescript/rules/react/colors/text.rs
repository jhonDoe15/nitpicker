//! JavaScript text as the color patterns see it: code points as the `u` flag reads them (a lone surrogate stays one
//! code point), with the character classes `\s`, `\w` and `\d` and the case folding of `iu`.

pub type Text<'t> = &'t [u32];

/// The code points of UTF-16 units, pairs joined.
pub fn decode(units: &[u16]) -> Vec<u32> {
    char::decode_utf16(units.iter().copied())
        .map(|decoded| decoded.map_or_else(|lone| u32::from(lone.unpaired_surrogate()), u32::from))
        .collect()
}

pub fn encode(text: Text) -> String {
    text.iter()
        .map(|code| char::from_u32(*code).unwrap_or('\u{fffd}'))
        .collect()
}

/// `\s`, and the characters `trim` removes.
pub fn is_space(code: u32) -> bool {
    matches!(
        code,
        0x09..=0x0d | 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff
    )
}

pub fn is_digit(code: u32) -> bool {
    (0x30..=0x39).contains(&code)
}

pub fn is_hex(code: u32) -> bool {
    is_digit(code) || (0x41..=0x46).contains(&code) || (0x61..=0x66).contains(&code)
}

/// `\w`, with the two extra characters `iu` adds when `folded`.
pub fn is_word(code: u32, folded: bool) -> bool {
    is_digit(code)
        || (0x41..=0x5a).contains(&code)
        || (0x61..=0x7a).contains(&code)
        || code == 0x5f
        || (folded && (code == 0x17f || code == 0x212a))
}

pub fn at(text: Text, index: usize) -> Option<u32> {
    text.get(index).copied()
}

pub fn before(text: Text, index: usize) -> Option<u32> {
    index.checked_sub(1).and_then(|before| text.get(before)).copied()
}

pub fn trimmed(text: Text) -> Text {
    let start = text.iter().position(|code| !is_space(*code)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|code| !is_space(*code))
        .map_or(start, |last| last + 1);
    &text[start..end]
}

/// One character of a pattern written in lower case, matched as `iu` matches it.
pub fn same_folded(code: u32, expected: char) -> bool {
    let expected = u32::from(expected);
    code == expected
        || ((0x61..=0x7a).contains(&expected) && code == expected - 0x20)
        || (expected == 0x73 && code == 0x17f)
        || (expected == 0x6b && code == 0x212a)
}

/// The end of `word` read at `index` as `iu` reads it, when it is there.
pub fn folded_word(text: Text, index: usize, word: &str) -> Option<usize> {
    let mut end = index;
    for expected in word.chars() {
        if !same_folded(at(text, end)?, expected) {
            return None;
        }
        end += 1;
    }
    Some(end)
}

/// The end of `word` read at `index` as `u` reads it.
pub fn exact_word(text: Text, index: usize, word: &str) -> Option<usize> {
    let mut end = index;
    for expected in word.chars() {
        if at(text, end)? != u32::from(expected) {
            return None;
        }
        end += 1;
    }
    Some(end)
}

pub fn skip_spaces(text: Text, mut index: usize) -> usize {
    while text.get(index).is_some_and(|code| is_space(*code)) {
        index += 1;
    }
    index
}

/// The first index from `index` where `stop` holds, or the end of the text.
pub fn until(text: Text, index: usize, stop: impl Fn(u32) -> bool) -> usize {
    text[index.min(text.len())..]
        .iter()
        .position(|code| stop(*code))
        .map_or(text.len(), |offset| index + offset)
}
