//! The token stream of Java and Kotlin source text that the source rules read. It cuts the text as the TypeScript
//! scanner `languages/java/adapters/reuse/source/tokens/jvm-tokens.mts` does, which still reads what stays in Node, so
//! both must agree on every token: the character tests below spell out what `\s`, `\w`, `\d` and `.` match in
//! JavaScript.
mod literals;
mod templates;
#[cfg(test)]
mod tests;

pub use templates::template;

use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Identifier,
    Number,
    Char,
    String,
    Operator,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Identifier => "identifier",
            Kind::Number => "number",
            Kind::Char => "char",
            Kind::String => "string",
            Kind::Operator => "operator",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Token<'a> {
    pub text: &'a str,
    pub kind: Kind,
    /// 1-based.
    pub line: u32,
}

/// The operators of more than one character, in the order they are tried.
const OPERATORS: [&str; 30] = [
    ">>>=", "<<=", ">>=", "...", "===", "!==", "..<", "?.", "?:", "::", "->", "==", "!=", "<=", ">=", "&&", "||", "++",
    "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "!!", "..", "<<",
];

/// JavaScript's `\s`: the Zs space separators, the ASCII controls, the line terminators and the byte order mark.
pub fn is_space(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

/// What JavaScript's `.` does not match.
fn is_line_end(character: char) -> bool {
    matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Whether a character outside ASCII is a letter (`\p{L}`), or with `numbers` a number (`\p{N}`) too.
fn is_wide_letter(character: char, numbers: bool) -> bool {
    static LETTER: OnceLock<[Regex; 2]> = OnceLock::new();
    let [letter, either] =
        LETTER.get_or_init(|| [r"^\p{L}$", r"^[\p{L}\p{N}]$"].map(|pattern| Regex::new(pattern).expect("pattern")));
    let pattern = if numbers { either } else { letter };
    pattern.is_match(character.encode_utf8(&mut [0; 4]))
}

fn starts_name(character: char) -> bool {
    if character.is_ascii() {
        character.is_ascii_alphabetic() || matches!(character, '_' | '$')
    } else {
        is_wide_letter(character, false)
    }
}

fn continues_name(character: char) -> bool {
    if character.is_ascii() {
        character.is_ascii_alphanumeric() || matches!(character, '_' | '$')
    } else {
        is_wide_letter(character, true)
    }
}

fn name_length(rest: &str) -> Option<usize> {
    let first = rest.chars().next()?;
    if first == '`' {
        let inner = rest[1..].find(['`', '\n'])?;
        return (inner > 0 && rest.as_bytes()[inner + 1] == b'`').then_some(inner + 2);
    }
    starts_name(first).then(|| {
        rest.char_indices()
            .find(|(_, character)| !continues_name(*character))
            .map_or(rest.len(), |(at, _)| at)
    })
}

fn run_length(bytes: &[u8], is_part: impl Fn(u8) -> bool) -> usize {
    bytes.iter().take_while(|byte| is_part(**byte)).count()
}

/// The length of a digit followed by digits and `_`, or 0.
fn digits_length(bytes: &[u8]) -> usize {
    if bytes.first().is_some_and(u8::is_ascii_digit) {
        run_length(bytes, |byte| byte.is_ascii_digit() || byte == b'_')
    } else {
        0
    }
}

fn exponent_length(bytes: &[u8]) -> usize {
    if !matches!(bytes.first(), Some(b'e' | b'E')) {
        return 0;
    }
    let digit = 1 + usize::from(matches!(bytes.get(1), Some(b'+' | b'-')));
    if bytes.get(digit).is_some_and(u8::is_ascii_digit) {
        digit + 1
    } else {
        0
    }
}

fn number_length(bytes: &[u8]) -> Option<usize> {
    let radix = bytes.first() == Some(&b'0')
        && matches!(bytes.get(1), Some(b'x' | b'X' | b'b' | b'B'))
        && bytes.get(2).copied().is_some_and(is_word);
    let mut length = if radix { 3 } else { digits_length(bytes) };
    if !radix {
        if bytes.get(length) == Some(&b'.') {
            let fraction = digits_length(&bytes[length + 1..]);
            length += if fraction > 0 { fraction + 1 } else { 0 };
        }
        if length == 0 {
            return None;
        }
        length += exponent_length(&bytes[length..]);
    }
    Some(length + run_length(&bytes[length..], is_word))
}

fn char_length(rest: &str) -> Option<usize> {
    let mut characters = rest.char_indices().skip(1);
    while let Some((at, character)) = characters.next() {
        match character {
            '\'' => return Some(at + 1),
            '\n' => return None,
            '\\' if characters.next().is_none_or(|(_, escaped)| is_line_end(escaped)) => return None,
            _ => {}
        }
    }
    None
}

fn operator_length(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    if bytes.get(1).is_some_and(|next| b"><=.?:-&|+!".contains(next)) {
        let known = OPERATORS.iter().find(|operator| rest.starts_with(**operator));
        if let Some(operator) = known {
            return operator.len();
        }
    }
    rest.chars().next().map_or(1, char::len_utf8)
}

fn next_token(source: &str, index: usize, kotlin: bool) -> (Option<Kind>, usize) {
    let rest = &source[index..];
    let first = rest.as_bytes()[0];
    if first == b'/' && rest.starts_with("//") {
        return (None, rest.find('\n').map_or(source.len(), |offset| index + offset));
    }
    if first == b'/' && rest.starts_with("/*") {
        return (None, literals::block_comment_end(source, index, kotlin));
    }
    if first == b'"' {
        return (Some(Kind::String), literals::string_end(source, index, kotlin));
    }
    if let Some(length) = name_length(rest) {
        return (Some(Kind::Identifier), index + length);
    }
    if let Some(length) = number_length(rest.as_bytes()) {
        return (Some(Kind::Number), index + length);
    }
    if first == b'\''
        && let Some(length) = char_length(rest)
    {
        return (Some(Kind::Char), index + length);
    }
    (Some(Kind::Operator), index + operator_length(rest))
}

fn next_non_space(source: &str, at: usize) -> Option<usize> {
    source[at..]
        .char_indices()
        .find(|(_, character)| !is_space(*character))
        .map(|(offset, _)| at + offset)
}

/// The tokens of Java or Kotlin source text, comments left out.
pub fn tokenize(source: &str, kotlin: bool) -> Vec<Token<'_>> {
    let mut tokens = Vec::with_capacity(source.len() / 6);
    let (mut at, mut line, mut counted) = (0, 1, 0);
    while let Some(index) = next_non_space(source, at) {
        let (kind, end) = next_token(source, index, kotlin);
        if let Some(kind) = kind {
            line += u32::try_from(memchr::memchr_iter(b'\n', &source.as_bytes()[counted..index]).count())
                .expect("a file of fewer than 4 billion lines");
            counted = index;
            tokens.push(Token {
                text: &source[index..end],
                kind,
                line,
            });
        }
        at = end;
    }
    tokens
}
