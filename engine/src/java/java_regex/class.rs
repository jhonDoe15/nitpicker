//! The part of a pattern between `[` and `]`.
use super::Reader;
use std::fmt::Write as _;

impl Reader<'_> {
    /// A class after `[`, with nested classes and `&&`; under `(?i)` each ASCII letter or range of them also lists the
    /// other case.
    pub fn class(&mut self) -> Option<String> {
        let mut out = String::from("[");
        if self.rest.starts_with('^') {
            self.rest = &self.rest[1..];
            out.push('^');
        }
        if self.rest.starts_with(']') {
            return None;
        }
        let mut last: Option<char> = None;
        loop {
            last = match self.take()? {
                ']' => {
                    out.push(']');
                    return Some(out);
                }
                '[' if self.rest.starts_with([':', '.', '=']) => return None,
                '[' => {
                    out.push_str(&self.class()?);
                    None
                }
                '&' if self.peek() == Some('&') => {
                    self.take();
                    if out.ends_with(['[', '^']) || self.rest.starts_with([']', '&']) {
                        return None;
                    }
                    out.push_str("&&");
                    None
                }
                '-' if last.is_some() && !self.rest.is_empty() && !self.rest.starts_with(']') => {
                    self.range_from(last?, &mut out)?;
                    None
                }
                '\\' => self.escape_in_class(&mut out)?,
                plain => {
                    if matches!(plain, '-' | '~' | '|') && self.peek() == Some(plain) {
                        return None;
                    }
                    self.plain_in_class(plain, &mut out)
                }
            };
        }
    }

    /// Writes the rest of a range whose first character is written already.
    fn range_from(&mut self, low: char, out: &mut String) -> Option<()> {
        let high = match self.take()? {
            '\\' => {
                let escaped = self.escape(true)?;
                single(&escaped)?
            }
            '[' | '&' => return None,
            plain => plain,
        };
        if high < low {
            return None;
        }
        let _ = write!(out, "-\\x{{{:X}}}", u32::from(high));
        if self.folds() {
            out.push_str(&other_case(low, high));
        }
        Some(())
    }

    /// Writes an escape inside a class; gives the character it stands for, if it stands for one.
    fn escape_in_class(&mut self, out: &mut String) -> Option<Option<char>> {
        let escaped = self.escape(true)?;
        let written = single(&escaped);
        out.push_str(&escaped);
        if let Some(letter) = written.filter(|letter| self.folds_alone(*letter)) {
            out.push(if letter.is_ascii_lowercase() {
                letter.to_ascii_uppercase()
            } else {
                letter.to_ascii_lowercase()
            });
        }
        Some(written)
    }

    /// Writes a character inside a class; gives it back when a range may start with it.
    fn plain_in_class(&self, plain: char, out: &mut String) -> Option<char> {
        if self.folds_alone(plain) {
            out.push(plain.to_ascii_lowercase());
            out.push(plain.to_ascii_uppercase());
            return None;
        }
        out.push_str(&fancy_regex::escape(&plain.to_string()));
        Some(plain)
    }

    /// Whether a character of a class is a letter to write in both cases: not when it starts a range.
    fn folds_alone(&self, character: char) -> bool {
        character.is_ascii_alphabetic() && self.folds() && !self.range_follows()
    }
}

/// The character an escape inside a class writes, when it writes one.
fn single(escaped: &str) -> Option<char> {
    if let Some(hex) = escaped.strip_prefix("\\x{").and_then(|rest| rest.strip_suffix('}')) {
        return char::from_u32(u32::from_str_radix(hex, 16).ok()?);
    }
    let mut chars = escaped.strip_prefix('\\').unwrap_or(escaped).chars();
    let only = chars.next()?;
    (chars.next().is_none() && !only.is_ascii_alphanumeric()).then_some(only)
}

/// The ranges of the other case of the ASCII letters between two characters.
fn other_case(low: char, high: char) -> String {
    let mut out = String::new();
    for (from, to, shift) in [('a', 'z', -32i32), ('A', 'Z', 32)] {
        let (start, end) = (low.max(from), high.min(to));
        if start <= end {
            let moved = |character: char| char::from_u32((character as i32 + shift) as u32).unwrap_or(character);
            let _ = write!(out, "{}-{}", moved(start), moved(end));
        }
    }
    out
}
