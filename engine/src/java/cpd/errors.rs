//! What PMD CPD says about a file it leaves out: the `LexException` message of a file its lexer stops in (the
//! `msg` of an `<error>` in `cpd.xml`), the `MalformedSourceException` line `CpdReport` writes to
//! `cpd-skipped.txt` for a malformed Unicode escape, and the file text as Java decodes bytes that are not UTF-8.
use super::lexer::Stop;
use super::text::{Lines, Malformed, Translated};
use std::fmt::Write as _;

const REPLACEMENT: char = '\u{fffd}';

/// `StringUtil.escapeJava`: NUL dropped, the usual backslash escapes, `\uxxxx` outside printable ASCII.
fn escaped_java(units: &[u16]) -> String {
    let mut out = String::new();
    for &unit in units {
        match unit {
            0 => {}
            0x08 => out.push_str("\\b"),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0c => out.push_str("\\f"),
            0x0d => out.push_str("\\r"),
            0x22 => out.push_str("\\\""),
            0x27 => out.push_str("\\'"),
            0x5c => out.push_str("\\\\"),
            0x20..=0x7e => out.push(char::from(unit as u8)),
            _ => {
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out
}

/// The message of the `LexException` PMD's generated Java lexer throws at `stop`, positions included: the line and
/// column are those of the caret after the last character read, one column back, then one column on (or the next
/// line) when the file ended; the text after `after :` is the token read so far, when the last try read two or
/// more characters.
pub fn lexical_error(file: &str, text: &[u16], stop: &Stop, translation: &mut Translated, lines: &Lines) -> String {
    let Stop {
        fail,
        token,
        attempt,
        state,
    } = *stop;
    let end_of_file = fail + 1 >= text.len();
    let read = (fail + 1).min(text.len());
    let after = match (read - attempt <= 1, end_of_file) {
        (true, _) => &text[..0],
        (false, true) => &text[token..],
        (false, false) => &text[token..fail],
    };
    let current = if end_of_file { text[text.len() - 1] } else { text[fail] };
    let (line, column) = lines.position(translation.to_input(read, true), true);
    let (mut line, mut column) = (i64::from(line), i64::from(column) - 1);
    if end_of_file {
        if current == 0x0a || current == 0x0d {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }
    let reason = if end_of_file {
        "<EOF> ".to_string()
    } else {
        format!("\"{}\" ({current}), ", escaped_java(&[current]))
    };
    format!(
        "LexException: Lexical error in file '{file}' at line {}, column {}: {reason}after : \"{}\" (in lexical state {state})",
        line.max(1),
        column.max(1),
        escaped_java(after)
    )
}

/// The line `CpdReport` writes to `cpd-skipped.txt` for a file whose Unicode escape PMD cannot read.
pub fn malformed_escape(file: &str, malformed: &Malformed, lines: &Lines) -> Option<String> {
    let (line, column) = lines.position(malformed.at, true);
    let escape = malformed.escape.as_deref()?;
    Some(format!(
        "{file}: net.sourceforge.pmd.lang.ast.impl.javacc.MalformedSourceException: Source format error in file \
         '{file}' at line {line}, column {column}: Invalid unicode escape {escape}"
    ))
}

/// The bytes as `new String(bytes, UTF_8)` reads them: each malformed sequence becomes U+FFFD as in Rust, except
/// a surrogate encoded in three bytes (`ED A0`-`ED BF` and the continuation after it), which Java replaces whole.
pub fn decoded(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut from = 0;
    let mut at = 0;
    while at + 1 < bytes.len() {
        if bytes[at] == 0xed && (0xa0..=0xbf).contains(&bytes[at + 1]) {
            out.push_str(&String::from_utf8_lossy(&bytes[from..at]));
            out.push(REPLACEMENT);
            at += if bytes.get(at + 2).is_some_and(|&next| next & 0xc0 == 0x80) {
                3
            } else {
                2
            };
            from = at;
        } else {
            at += 1;
        }
    }
    out.push_str(&String::from_utf8_lossy(&bytes[from..]));
    out
}
