//! A source with its literals or comments blanked. A blanked stretch keeps its length in bytes, so both views share
//! their offsets, and holds one space for each UTF-16 code unit it blanks, the rest being filler that no output
//! keeps: the identity of a finding hashes these spaces.
use regex::{Captures, Regex};
use std::sync::LazyLock;

pub const FILLER: char = '\u{1}';

/// What `\s` matches in JavaScript, and the filler, which only stands where a space does.
pub const SPACE: &str =
    r"[\t\n\x0B\x0C\r \x01\u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]";

static LITERALS_AND_COMMENTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#""""(?:[^\\]|\\(?s:.))*?""""#,
        r#"|"(?:[^"\\\n]|\\[^\n\r\u{2028}\u{2029}])*""#,
        r#"|'(?:[^'\\\n]|\\[^\n\r\u{2028}\u{2029}])*'"#,
        r"|//[^\n]*|/\*(?s:.)*?\*/",
    ))
    .expect("a valid pattern")
});

static UNICODE_ESCAPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\\u+([0-9a-fA-F]{4})").expect("a valid pattern"));

pub struct Views {
    pub code: String,
    pub without_comments: String,
}

/// The source with its `\uXXXX` escapes read, the way the compiler reads them.
pub fn unescaped(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let (mut last, mut high) = (0, None::<u32>);
    for found in UNICODE_ESCAPE.captures_iter(source) {
        let whole = found.get(0).expect("a match");
        let unit = u32::from_str_radix(&found[1], 16).expect("four hex digits");
        let between = &source[last..whole.start()];
        if high.is_some() && !(between.is_empty() && (0xDC00..0xE000).contains(&unit)) {
            out.push(char::REPLACEMENT_CHARACTER);
            high = None;
        }
        out.push_str(between);
        last = whole.end();
        match (high.take(), unit) {
            (Some(first), low) => {
                let joined = 0x10000 + ((first - 0xD800) << 10) + (low - 0xDC00);
                out.push(char::from_u32(joined).unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            (None, 0xD800..0xDC00) => high = Some(unit),
            (None, _) => out.push(char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER)),
        }
    }
    if high.is_some() {
        out.push(char::REPLACEMENT_CHARACTER);
    }
    out.push_str(&source[last..]);
    out
}

fn blank(text: &str, out: &mut String) {
    for character in text.chars() {
        if character == '\n' {
            out.push('\n');
            continue;
        }
        let units = character.len_utf16();
        out.extend(std::iter::repeat_n(' ', units));
        out.extend(std::iter::repeat_n(FILLER, character.len_utf8() - units));
    }
}

pub fn views(source: &str) -> Views {
    let code = LITERALS_AND_COMMENTS.replace_all(source, |token: &Captures| {
        let token = &token[0];
        let mut out = String::with_capacity(token.len());
        if token.starts_with('/') {
            blank(token, &mut out);
        } else {
            out.push_str(&token[..1]);
            blank(&token[1..token.len() - 1], &mut out);
            out.push_str(&token[token.len() - 1..]);
        }
        out
    });
    let without_comments = LITERALS_AND_COMMENTS.replace_all(source, |token: &Captures| {
        let token = &token[0];
        let mut out = String::with_capacity(token.len());
        if token.starts_with('/') {
            blank(token, &mut out);
        } else {
            out.push_str(token);
        }
        out
    });
    Views {
        code: code.into_owned(),
        without_comments: without_comments.into_owned(),
    }
}
