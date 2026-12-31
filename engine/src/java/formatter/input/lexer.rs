use super::literals::{has_plain_escapes, is_number, is_quoted};
use super::newlines::{line_ending, lines};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Word,
    Number,
    Quoted,
    Sign,
    End,
    Newline,
    Space,
    LineComment,
    BlockComment,
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

/// Whether a sign outside of ASCII may be in a name. It is one of a class of signs that JDK 21 knows.
fn is_in(classes: &LazyLock<Regex>, character: char) -> bool {
    !character.is_ascii() && classes.is_match(character.encode_utf8(&mut [0; 4]))
}

fn is_word_start(character: char) -> bool {
    static LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[[\p{L}\p{Nl}]&&\p{Age=15.0}]").expect("pattern"));
    matches!(character, '_' | '$' | 'a'..='z' | 'A'..='Z') || is_in(&LETTER, character)
}

fn is_word_part(character: char) -> bool {
    static DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{Nd}&&\p{Age=15.0}]").expect("pattern"));
    is_word_start(character) || character.is_ascii_digit() || is_in(&DIGIT, character)
}

/// Whether the text ends with a minus and comments behind it. What the original makes of a number there is left to it.
fn is_minus_with_comment(text: &str, pieces: &[Piece]) -> bool {
    let mut before = pieces
        .iter()
        .rev()
        .skip_while(|piece| matches!(piece.kind, Kind::Space | Kind::Newline))
        .peekable();
    let is_comment = |piece: &Piece| matches!(piece.kind, Kind::LineComment | Kind::BlockComment);
    if !before.peek().is_some_and(|piece| is_comment(piece)) {
        return false;
    }
    let code = before.find(|piece| !is_comment(piece) && !matches!(piece.kind, Kind::Space | Kind::Newline));
    code.is_some_and(|piece| &text[piece.start..piece.end] == "-")
}

fn number_end(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let is_hex = bytes[start] == b'0' && matches!(bytes.get(start + 1), Some(b'x' | b'X'));
    let mut at = start;
    while let Some(byte) = bytes.get(at) {
        let signed = matches!(byte, b'+' | b'-') && at > start && {
            let before = bytes[at - 1].to_ascii_lowercase();
            if is_hex { before == b'p' } else { before == b'e' }
        };
        if !(byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.') || signed) {
            break;
        }
        at += 1;
    }
    at
}

fn quoted_end(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let block = text[start..].starts_with("\"\"\"");
    let quote = bytes[start];
    let mut at = start + if block { 3 } else { 1 };
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'\n' | b'\r' if !block => return None,
            _ if block && text.as_bytes()[at..].starts_with(b"\"\"\"") => return Some(at + 3),
            byte if !block && byte == quote => return Some(at + 1),
            _ => at += 1,
        }
    }
    None
}

fn spaces(text: &str, start: usize, end: usize, pieces: &mut Vec<Piece>) {
    let mut at = start;
    for line in lines(&text[start..end]) {
        let newline = line_ending(line).len();
        let blank = line.len() - newline;
        if blank > 0 {
            pieces.push(Piece {
                kind: Kind::Space,
                start: at,
                end: at + blank,
            });
        }
        if newline > 0 {
            pieces.push(Piece {
                kind: Kind::Newline,
                start: at + blank,
                end: at + line.len(),
            });
        }
        at += line.len();
    }
}

/// The pieces that make up the text, every sign on its own; nothing for a text the formatter would not read, or that
/// has a Unicode escape outside of quotes and comments.
pub fn pieces(text: &str) -> Option<Vec<Piece>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        let second = rest.as_bytes().get(1);
        let (kind, end) = match first {
            ' ' | '\t' | '\n' | '\r' | '\u{c}' => {
                let length = rest.find(|other| !matches!(other, ' ' | '\t' | '\n' | '\r' | '\u{c}'));
                let end = at + length.unwrap_or(rest.len());
                spaces(text, at, end, &mut found);
                at = end;
                continue;
            }
            '/' if second == Some(&b'/') => (Kind::LineComment, at + rest.find(['\r', '\n']).unwrap_or(rest.len())),
            '/' if second == Some(&b'*') => (Kind::BlockComment, at + 2 + rest[2..].find("*/")? + 2),
            '"' | '\'' => (Kind::Quoted, quoted_end(text, at)?),
            '0'..='9' => (Kind::Number, number_end(text, at)),
            '.' if second.is_some_and(u8::is_ascii_digit) => (Kind::Number, number_end(text, at)),
            _ if is_word_start(first) => (
                Kind::Word,
                at + rest.find(|other| !is_word_part(other)).unwrap_or(rest.len()),
            ),
            '!'..='~' if !matches!(first, '\\' | '#' | '`') => (Kind::Sign, at + 1),
            _ => return None,
        };
        let is_read = match kind {
            Kind::Number => {
                let is_negated = text[..at].trim_end().ends_with('-');
                !is_minus_with_comment(text, &found) && is_number(&text[at..end], is_negated)
            }
            Kind::Quoted => is_quoted(&text[at..end]) && has_plain_escapes(&text[at..end]),
            Kind::LineComment | Kind::BlockComment => has_plain_escapes(&text[at..end]),
            _ => true,
        };
        if !is_read {
            return None;
        }
        found.push(Piece { kind, start: at, end });
        at = end;
    }
    found.push(Piece {
        kind: Kind::End,
        start: at,
        end: at,
    });
    Some(found)
}
