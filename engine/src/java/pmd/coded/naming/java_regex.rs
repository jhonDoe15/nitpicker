//! A `java.util.regex` pattern of a naming rule property as the Rust engine's regex, or nothing when the Rust form
//! could match differently. Java's `(?i)` folds ASCII letters only (unless `(?u)` is given), so each ASCII letter of
//! a case-insensitive part is written with both cases and the Rust pattern carries no `i` flag. Java's shorthand and
//! POSIX classes are ASCII only, where the Rust engine's are Unicode.

use std::fmt::Write as _;

/// Classes as the Rust regex writes them; `case` marks those whose meaning changes under `(?i)` in Java.
const CLASSES: &[(&str, &str, bool)] = &[
    ("w", "[0-9A-Za-z_]", false),
    ("W", "[^0-9A-Za-z_]", false),
    ("d", "[0-9]", false),
    ("D", "[^0-9]", false),
    ("s", "[ \\t\\n\\x0B\\f\\r]", false),
    ("S", "[^ \\t\\n\\x0B\\f\\r]", false),
    ("p{Lower}", "[a-z]", true),
    ("p{Upper}", "[A-Z]", true),
    ("p{ASCII}", "[\\x00-\\x7F]", false),
    ("p{Alpha}", "[a-zA-Z]", false),
    ("p{Digit}", "[0-9]", false),
    ("p{Alnum}", "[a-zA-Z0-9]", false),
    ("p{Punct}", "[!-/:-@\\[-`{-~]", false),
    ("p{Graph}", "[!-~]", false),
    ("p{Print}", "[ -~]", false),
    ("p{Blank}", "[ \\t]", false),
    ("p{Cntrl}", "[\\x00-\\x1F\\x7F]", false),
    ("p{XDigit}", "[0-9a-fA-F]", false),
    ("p{Space}", "[ \\t\\n\\x0B\\f\\r]", false),
    ("p{javaLowerCase}", "\\p{Lowercase}", true),
    ("p{javaUpperCase}", "\\p{Uppercase}", true),
    ("p{IsAlphabetic}", "\\p{Alphabetic}", false),
    ("p{IsLetter}", "\\p{L}", false),
    ("p{IsDigit}", "\\p{Nd}", false),
    ("p{L}", "\\p{L}", false),
    ("p{IsL}", "\\p{L}", false),
    ("p{Lu}", "\\p{Lu}", true),
    ("p{IsLu}", "\\p{Lu}", true),
    ("p{Ll}", "\\p{Ll}", true),
    ("p{IsLl}", "\\p{Ll}", true),
    ("p{N}", "\\p{N}", false),
    ("p{Nd}", "\\p{Nd}", false),
    ("p{IsNd}", "\\p{Nd}", false),
];

/// Characters an escape outside the classes above stands for.
const PLAIN: &[(char, &str)] = &[
    ('t', "\\t"),
    ('n', "\\n"),
    ('r', "\\r"),
    ('f', "\\f"),
    ('a', "\\x07"),
    ('e', "\\x1B"),
];

struct Reader<'a> {
    rest: &'a str,
    out: String,
    /// Whether `(?i)` is on, one entry per open group.
    folds: Vec<bool>,
}

/// The Rust form of a Java pattern, or nothing when it uses what this port does not know to match the same.
pub fn translated(java: &str) -> Option<String> {
    let mut reader = Reader {
        rest: java,
        out: String::with_capacity(java.len() * 2),
        folds: vec![false],
    };
    while let Some(next) = reader.take() {
        match next {
            '(' => reader.group()?,
            ')' => {
                reader.folds.pop();
                if reader.folds.is_empty() {
                    return None;
                }
                reader.out.push(')');
            }
            '[' => {
                let class = reader.class()?;
                reader.out.push_str(&class);
            }
            '\\' => {
                let escaped = reader.escape(false)?;
                reader.out.push_str(&escaped);
            }
            other => {
                let literal = reader.literal(other);
                reader.out.push_str(&literal);
            }
        }
    }
    (reader.folds.len() == 1).then_some(reader.out)
}

impl Reader<'_> {
    fn take(&mut self) -> Option<char> {
        let next = self.rest.chars().next()?;
        self.rest = &self.rest[next.len_utf8()..];
        Some(next)
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    /// Whether a range dash follows: `-` not closing the class.
    fn range_follows(&self) -> bool {
        self.rest
            .strip_prefix('-')
            .is_some_and(|after| !after.is_empty() && !after.starts_with(']'))
    }

    fn folds(&self) -> bool {
        self.folds.last().copied().unwrap_or(false)
    }

    /// A character that stands for itself, also where it is a regex operator (`\\.`, `\\Q.\\E`).
    fn quoted(&self, character: char) -> String {
        if character.is_ascii_alphabetic() && self.folds() {
            format!("[{}{}]", character.to_ascii_lowercase(), character.to_ascii_uppercase())
        } else {
            fancy_regex::escape(&character.to_string()).into_owned()
        }
    }

    fn literal(&self, character: char) -> String {
        if character.is_ascii_alphabetic() && self.folds() {
            format!("[{}{}]", character.to_ascii_lowercase(), character.to_ascii_uppercase())
        } else if "^$.|*+?{}".contains(character) {
            character.to_string()
        } else {
            fancy_regex::escape(&character.to_string()).into_owned()
        }
    }

    /// A group opening after `(`: flags change the fold of the group they are in, or of their own `(?i:` group.
    fn group(&mut self) -> Option<()> {
        let folds = self.folds();
        if !self.rest.starts_with('?') {
            self.folds.push(folds);
            self.out.push('(');
            return Some(());
        }
        for opening in ["?:", "?=", "?!", "?<=", "?<!", "?>"] {
            if let Some(after) = self.rest.strip_prefix(opening) {
                self.rest = after;
                self.folds.push(folds);
                self.out.push('(');
                self.out.push_str(opening);
                return Some(());
            }
        }
        let end = self.rest.find([')', ':'])?;
        let (flags, after) = self.rest[1..].split_at(end - 1);
        let mut on = true;
        let mut fold = folds;
        let mut kept = String::new();
        for flag in flags.chars() {
            match flag {
                '-' if on => on = false,
                'i' => fold = on,
                's' | 'm' => {
                    if !on && !kept.contains('-') {
                        kept.push('-');
                    }
                    kept.push(flag);
                }
                _ => return None,
            }
        }
        self.rest = &after[1..];
        let written = if kept.is_empty() {
            String::new()
        } else {
            format!("(?{kept}")
        };
        if after.starts_with(':') {
            self.folds.push(fold);
            self.out.push_str(if written.is_empty() { "(?:" } else { &written });
            if !written.is_empty() {
                self.out.push(':');
            }
        } else {
            *self.folds.last_mut()? = fold;
            if !written.is_empty() {
                self.out.push_str(&written);
                self.out.push(')');
            }
        }
        Some(())
    }

    /// An escape after `\`, outside or inside (`within`) a class.
    fn escape(&mut self, within: bool) -> Option<String> {
        if let Some((java, rust, case)) = CLASSES.iter().find(|(java, _, _)| self.rest.starts_with(java)) {
            if *case && self.folds() {
                return None;
            }
            self.rest = &self.rest[java.len()..];
            return Some(if within {
                rust.strip_prefix('[')
                    .and_then(|inner| inner.strip_suffix(']'))
                    .filter(|inner| !inner.starts_with('^'))
                    .unwrap_or(rust)
                    .to_string()
            } else {
                rust.to_string()
            });
        }
        let next = self.take()?;
        if let Some((_, rust)) = PLAIN.iter().find(|(java, _)| *java == next) {
            return Some(rust.to_string());
        }
        match next {
            'x' => {
                let digits: String = self.rest.chars().take(2).collect();
                (digits.len() == 2 && digits.chars().all(|digit| digit.is_ascii_hexdigit()))
                    .then(|| self.rest = &self.rest[2..])?;
                self.code(u32::from_str_radix(&digits, 16).ok()?, within)
            }
            'u' => {
                let digits: String = self.rest.chars().take(4).collect();
                (digits.len() == 4 && digits.chars().all(|digit| digit.is_ascii_hexdigit()))
                    .then(|| self.rest = &self.rest[4..])?;
                self.code(u32::from_str_radix(&digits, 16).ok()?, within)
            }
            'Q' => {
                let (quoted, after) = self.rest.split_once("\\E").unwrap_or((self.rest, ""));
                self.rest = after;
                Some(quoted.chars().map(|character| self.quoted(character)).collect())
            }
            'A' | 'z' if !within => Some(format!("\\{next}")),
            other if other.is_ascii_alphanumeric() => None,
            other => Some(if within {
                format!("\\{other}")
            } else {
                self.quoted(other)
            }),
        }
    }

    fn code(&self, value: u32, within: bool) -> Option<String> {
        let character = char::from_u32(value)?;
        Some(if within {
            format!("\\x{{{value:X}}}")
        } else if character.is_ascii_alphabetic() {
            self.literal(character)
        } else {
            format!("\\x{{{value:X}}}")
        })
    }

    /// A class after `[`, with nested classes and `&&`; under `(?i)` each ASCII letter or range of them also lists the
    /// other case.
    fn class(&mut self) -> Option<String> {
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
            let next = self.take()?;
            match next {
                ']' => {
                    out.push(']');
                    return Some(out);
                }
                '[' => {
                    out.push_str(&self.class()?);
                    last = None;
                }
                '&' if self.peek() == Some('&') => {
                    self.take();
                    if out.ends_with(['[', '^']) || self.rest.starts_with([']', '&']) {
                        return None;
                    }
                    out.push_str("&&");
                    last = None;
                }
                '-' if last.is_some() && !self.rest.is_empty() && !self.rest.starts_with(']') => {
                    let high = match self.take()? {
                        '\\' => {
                            let escaped = self.escape(true)?;
                            single(&escaped)?
                        }
                        '[' | '&' => return None,
                        plain => plain,
                    };
                    let low = last.take()?;
                    if high < low {
                        return None;
                    }
                    out.push('-');
                    let _ = write!(out, "\\x{{{:X}}}", u32::from(high));
                    if self.folds() {
                        out.push_str(&other_case(low, high));
                    }
                }
                '\\' => {
                    let escaped = self.escape(true)?;
                    last = single(&escaped);
                    out.push_str(&escaped);
                    if let Some(letter) =
                        last.filter(|letter| letter.is_ascii_alphabetic() && self.folds() && !self.range_follows())
                    {
                        out.push(if letter.is_ascii_lowercase() {
                            letter.to_ascii_uppercase()
                        } else {
                            letter.to_ascii_lowercase()
                        });
                    }
                }
                plain => {
                    if matches!(plain, '-' | '~' | '|') && self.peek() == Some(plain) {
                        return None;
                    }
                    if plain.is_ascii_alphabetic() && self.folds() && !self.range_follows() {
                        out.push(plain.to_ascii_lowercase());
                        out.push(plain.to_ascii_uppercase());
                        last = None;
                        continue;
                    }
                    out.push_str(&fancy_regex::escape(&plain.to_string()));
                    last = Some(plain);
                }
            }
        }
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
