//! A `java.util.regex` pattern of a naming rule property as the Rust engine's regex, or nothing when the Rust form
//! could match differently. Java's `(?i)` folds ASCII letters only (unless `(?u)` is given), so each ASCII letter of
//! a case-insensitive part is written with both cases and the Rust pattern carries no `i` flag. Java's shorthand and
//! POSIX classes are ASCII only, where the Rust engine's are Unicode.
mod class;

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

/// `.` outside `(?s)`: Java stops at more line ends than the Rust engine.
const DOT: &str = "[^\\n\\r\\x{85}\\x{2028}\\x{2029}]";

#[derive(Clone, Copy, Default)]
struct Flags {
    /// `(?i)`
    folds: bool,
    /// `(?s)`
    dot_is_all: bool,
}

struct Reader<'a> {
    rest: &'a str,
    out: String,
    /// The flags that are on, one entry per open group.
    flags: Vec<Flags>,
}

/// The Rust form of a Java pattern, or nothing when it uses what this port does not know to match the same.
pub fn translated(java: &str) -> Option<String> {
    let mut reader = Reader {
        rest: java,
        out: String::with_capacity(java.len() * 2),
        flags: vec![Flags::default()],
    };
    while let Some(next) = reader.take() {
        match next {
            '(' => reader.group()?,
            ')' => {
                reader.flags.pop();
                if reader.flags.is_empty() {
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
            '{' => reader.count()?,
            '.' => reader
                .out
                .push_str(if reader.flags().dot_is_all { "(?s:.)" } else { DOT }),
            other => {
                let literal = reader.literal(other);
                reader.out.push_str(&literal);
            }
        }
    }
    (reader.flags.len() == 1).then_some(reader.out)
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

    fn flags(&self) -> Flags {
        self.flags.last().copied().unwrap_or_default()
    }

    /// A count after `{`, as in `a{2,3}`; nothing for one Java refuses or that stands beside another quantifier.
    fn count(&mut self) -> Option<()> {
        let (count, after) = self.rest.split_once('}')?;
        let (least, most) = count.split_once(',').unwrap_or((count, count));
        let number = |digits: &str| {
            let is_plain = digits.bytes().all(|digit| digit.is_ascii_digit());
            digits.parse::<u32>().ok().filter(|_| is_plain)
        };
        let least = number(least)?;
        let is_possessive = after.starts_with('+');
        let is_repeated = self.out.ends_with(['*', '+', '?', '}']) && !self.out.ends_with("\\}");
        if is_possessive || is_repeated || !most.is_empty() && number(most)? < least {
            return None;
        }
        self.out.push_str(&format!("{{{count}}}"));
        self.rest = after;
        Some(())
    }

    fn folds(&self) -> bool {
        self.flags().folds
    }

    /// A character that stands for itself, also where it is a regex operator (`\\.`, `\\Q.\\E`).
    fn quoted(&self, character: char) -> String {
        if character.is_ascii_alphabetic() && self.folds() {
            format!("[{}{}]", character.to_ascii_lowercase(), character.to_ascii_uppercase())
        } else {
            fancy_regex::escape(&character.to_string()).into_owned()
        }
    }

    fn quoted_in(&self, character: char, within: bool) -> String {
        if within && character.is_ascii_punctuation() {
            format!("\\{character}")
        } else {
            self.quoted(character)
        }
    }

    fn literal(&self, character: char) -> String {
        if character.is_ascii_alphabetic() && self.folds() {
            format!("[{}{}]", character.to_ascii_lowercase(), character.to_ascii_uppercase())
        } else if "^$|*+?".contains(character) {
            character.to_string()
        } else {
            fancy_regex::escape(&character.to_string()).into_owned()
        }
    }

    /// A group opening after `(`: flags change the fold of the group they are in, or of their own `(?i:` group.
    fn group(&mut self) -> Option<()> {
        let flags = self.flags();
        if !self.rest.starts_with('?') {
            self.flags.push(flags);
            self.out.push('(');
            return Some(());
        }
        let openings = ["?:", "?=", "?!", "?<=", "?<!", "?>"];
        if let Some(opening) = openings.iter().find(|opening| self.rest.starts_with(**opening)) {
            self.rest = &self.rest[opening.len()..];
            self.flags.push(flags);
            self.out.push('(');
            self.out.push_str(opening);
            return Some(());
        }
        let end = self.rest.find([')', ':'])?;
        let (written, after) = self.rest[1..].split_at(end - 1);
        let flags = read_flags(written, flags)?;
        self.rest = &after[1..];
        if after.starts_with(':') {
            self.flags.push(flags);
            self.out.push_str("(?:");
        } else {
            if self.rest.starts_with(['*', '+', '?', '{']) {
                return None;
            }
            *self.flags.last_mut()? = flags;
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
                if within && after.starts_with('-') {
                    return None;
                }
                Some(
                    quoted
                        .chars()
                        .map(|character| self.quoted_in(character, within))
                        .collect(),
                )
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
}

/// The flags after those written in a group; nothing for one that is not known. `(?m)` is not: its line ends differ.
fn read_flags(written: &str, mut flags: Flags) -> Option<Flags> {
    let mut on = true;
    for flag in written.chars() {
        match flag {
            '-' if on => on = false,
            'i' => flags.folds = on,
            's' => flags.dot_is_all = on,
            'm' if !on => {}
            _ => return None,
        }
    }
    Some(flags)
}
