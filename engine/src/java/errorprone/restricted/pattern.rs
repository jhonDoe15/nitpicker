//! `Pattern.matches(allowedOnPath, uri)` for the part of java.util.regex syntax whose meaning on a file URI is the same
//! in `fancy_regex`, a backtracking matcher like Java's. A URI holds only printable ASCII without spaces (`file_uri`
//! escapes the rest), so `.`, the classes and `$` agree; quantifiers (possessive ones too), groups, look-around, back
//! references, `\Q...\E` quoting and alternation decide whether a whole match exists the same way in both, and so do
//! the flags `i`, `s`, `m`, `d` and `u` in an ASCII pattern. Anything else (`\p`, class intersections, other flags,
//! back references the engine cannot number for sure, and every syntax error) gives `None`, and the caller lets
//! Error Prone decide; so does a match that runs out of `fancy_regex`'s backtracking budget.

use std::fmt::Write as _;

/// Escapes in and out of classes that stand for an ASCII class.
fn class_escape(letter: char) -> Option<&'static str> {
    Some(match letter {
        'd' => "0-9",
        'w' => "a-zA-Z_0-9",
        's' => " \\t\\n\\x0B\\x0C\\r",
        _ => return None,
    })
}

/// Escapes of one character.
fn char_escape(letter: char) -> Option<char> {
    Some(match letter {
        't' => '\t',
        'n' => '\n',
        'r' => '\r',
        'f' => '\u{c}',
        'a' => '\u{7}',
        'e' => '\u{1b}',
        other if !other.is_ascii_alphanumeric() && other.is_ascii() => other,
        _ => return None,
    })
}

fn literal(character: char, out: &mut String) {
    out.push_str(&regex::escape(&character.to_string()));
}

struct Parser<'a> {
    chars: &'a [char],
    at: usize,
    depth: usize,
    /// Capturing groups closed so far: a back reference must name one of them.
    closed: usize,
    names: Vec<String>,
    closed_names: Vec<String>,
}

enum Group {
    Plain,
    Capturing(Option<String>),
    /// A flag setting without a body, such as `(?i)`.
    Flags,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn next(&mut self) -> Option<char> {
        let found = self.peek()?;
        self.at += 1;
        Some(found)
    }

    /// One class item that stands for one character, as the `regex` crate writes it.
    fn class_char(&mut self) -> Option<char> {
        match self.next()? {
            '\\' => char_escape(self.next()?),
            '[' | '&' => None,
            other => Some(other),
        }
    }

    fn class(&mut self, out: &mut String) -> Option<()> {
        out.push('[');
        if self.peek() == Some('^') {
            self.at += 1;
            out.push('^');
        }
        let mut items = 0;
        loop {
            match self.peek()? {
                ']' if items > 0 => {
                    self.at += 1;
                    break;
                }
                ']' => return None,
                '\\' if self.chars.get(self.at + 1).copied().and_then(class_escape).is_some() => {
                    let letter = self.chars[self.at + 1];
                    self.at += 2;
                    if self.peek() == Some('-') && self.chars.get(self.at + 1) != Some(&']') {
                        return None;
                    }
                    out.push_str(class_escape(letter)?);
                }
                _ => {
                    let first = self.class_char()?;
                    if self.peek() == Some('-') && self.chars.get(self.at + 1).is_some_and(|after| *after != ']') {
                        self.at += 1;
                        let last = self.class_char()?;
                        if last < first {
                            return None;
                        }
                        literal(first, out);
                        out.push('-');
                        literal(last, out);
                    } else {
                        literal(first, out);
                    }
                }
            }
            items += 1;
        }
        out.push(']');
        Some(())
    }

    /// A quantifier after an atom, with its lazy `?`; possessive ones are refused.
    fn quantifier(&mut self, out: &mut String) -> Option<()> {
        match self.peek() {
            Some(symbol @ ('*' | '+' | '?')) => {
                self.at += 1;
                out.push(symbol);
            }
            Some('{') => {
                self.at += 1;
                let digits = |parser: &mut Self| {
                    let start = parser.at;
                    while parser.peek().is_some_and(|c| c.is_ascii_digit()) {
                        parser.at += 1;
                    }
                    let text: String = parser.chars[start..parser.at].iter().collect();
                    (!text.is_empty()).then(|| text.parse::<u32>().ok()).flatten()
                };
                let low = digits(self)?;
                let high = if self.peek() == Some(',') {
                    self.at += 1;
                    if self.peek() == Some('}') {
                        None
                    } else {
                        Some(digits(self)?)
                    }
                } else {
                    Some(low)
                };
                if self.next()? != '}'
                    || high.is_some_and(|high| high < low)
                    || low > 1000
                    || high.is_some_and(|high| high > 1000)
                {
                    return None;
                }
                match (low, high) {
                    (low, Some(high)) if low == high => {
                        let _ = write!(out, "{{{low}}}");
                    }
                    (low, Some(high)) => {
                        let _ = write!(out, "{{{low},{high}}}");
                    }
                    (low, None) => {
                        let _ = write!(out, "{{{low},}}");
                    }
                }
            }
            _ => return Some(()),
        }
        match self.peek() {
            Some(mode @ ('?' | '+')) => {
                self.at += 1;
                out.push(mode);
            }
            Some('*' | '{') => return None,
            _ => {}
        }
        Some(())
    }

    /// The inside of `(?` up to the group's body, written for `fancy_regex`.
    fn group_kind(&mut self, out: &mut String) -> Option<Group> {
        let kind = match self.peek()? {
            ':' | '=' | '!' | '>' => Some(self.next()?),
            '<' if matches!(self.chars.get(self.at + 1), Some('=' | '!')) => {
                self.at += 2;
                let _ = write!(out, "(?<{}", self.chars[self.at - 1]);
                return Some(Group::Plain);
            }
            '<' => {
                self.at += 1;
                let name = self.group_name()?;
                if self.names.contains(&name) {
                    return None;
                }
                self.names.push(name.clone());
                let _ = write!(out, "(?P<{name}>");
                return Some(Group::Capturing(Some(name)));
            }
            _ => None,
        };
        if let Some(kind) = kind {
            let _ = write!(out, "(?{kind}");
            return Some(Group::Plain);
        }
        out.push_str("(?");
        let mut seen = 0;
        loop {
            match self.next()? {
                flag @ ('i' | 's' | 'm') => out.push(flag),
                'd' | 'u' => {}
                ':' if seen > 0 => {
                    out.push(':');
                    return Some(Group::Plain);
                }
                ')' if seen > 0 => {
                    out.push(')');
                    return Some(Group::Flags);
                }
                _ => return None,
            }
            seen += 1;
        }
    }

    /// A group name after `(?<` or `\k<`, through its `>`: a letter, then letters and digits.
    fn group_name(&mut self) -> Option<String> {
        let mut name = String::new();
        loop {
            match self.next()? {
                '>' if !name.is_empty() => return Some(name),
                c if c.is_ascii_alphabetic() || (c.is_ascii_digit() && !name.is_empty()) => name.push(c),
                _ => return None,
            }
        }
    }

    fn alternatives(&mut self, out: &mut String) -> Option<()> {
        loop {
            match self.peek() {
                None => return Some(()),
                Some(')') => return (self.depth > 0).then_some(()),
                Some('|') => {
                    self.at += 1;
                    out.push('|');
                }
                Some('*' | '+' | '?' | '{') => return None,
                Some(_) => {
                    self.atom(out)?;
                    self.quantifier(out)?;
                }
            }
        }
    }

    fn atom(&mut self, out: &mut String) -> Option<()> {
        match self.next()? {
            '.' => out.push('.'),
            '^' => out.push('^'),
            '$' => out.push('$'),
            '[' => self.class(out)?,
            '(' => {
                let group = if self.peek() == Some('?') {
                    self.at += 1;
                    self.group_kind(out)?
                } else {
                    out.push('(');
                    Group::Capturing(None)
                };
                if matches!(group, Group::Flags) {
                    return Some(());
                }
                self.depth += 1;
                self.alternatives(out)?;
                self.depth -= 1;
                if self.next()? != ')' {
                    return None;
                }
                out.push(')');
                if let Group::Capturing(name) = group {
                    self.closed += 1;
                    self.closed_names.extend(name);
                }
            }
            '\\' => {
                let letter = self.next()?;
                if letter == 'Q' {
                    if self.peek() == Some('\\') && self.chars.get(self.at + 1) == Some(&'E') {
                        return None;
                    }
                    while self.peek().is_some()
                        && !(self.peek() == Some('\\') && self.chars.get(self.at + 1) == Some(&'E'))
                    {
                        literal(self.next()?, out);
                    }
                    if self.peek().is_some() {
                        self.at += 2;
                    }
                    return Some(());
                }
                if letter == 'k' {
                    if self.next()? != '<' {
                        return None;
                    }
                    let name = self.group_name()?;
                    if !self.closed_names.contains(&name) {
                        return None;
                    }
                    let _ = write!(out, "\\k<{name}>");
                    return Some(());
                }
                if let Some(number) = letter.to_digit(10).filter(|number| *number > 0) {
                    if self.peek().is_some_and(|after| after.is_ascii_digit()) {
                        return None;
                    }
                    if number as usize > self.closed {
                        return None;
                    }
                    let _ = write!(out, "\\{number}");
                    return Some(());
                }
                if let Some(class) = class_escape(letter) {
                    let _ = write!(out, "[{class}]");
                } else if let Some(class) =
                    class_escape(letter.to_ascii_lowercase()).filter(|_| letter.is_ascii_uppercase())
                {
                    let _ = write!(out, "[^{class}]");
                } else {
                    literal(char_escape(letter)?, out);
                }
            }
            other => literal(other, out),
        }
        Some(())
    }
}

/// The pattern written for the `regex` crate so that it matches a whole URI exactly when Java's would.
pub fn translated(pattern: &str) -> Option<String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut parser = Parser {
        chars: &chars,
        at: 0,
        depth: 0,
        closed: 0,
        names: Vec::new(),
        closed_names: Vec::new(),
    };
    let mut out = String::from("^(?:");
    parser.alternatives(&mut out)?;
    if parser.at != chars.len() {
        return None;
    }
    let flagged = out.contains("(?i") || out.contains("(?s") || out.contains("(?m");
    if flagged && !pattern.is_ascii() {
        return None;
    }
    let referenced =
        parser.closed > 0 && (pattern.contains("\\k<") || (1..=9).any(|digit| pattern.contains(&format!("\\{digit}"))));
    if referenced && out.contains("(?i") {
        return None;
    }
    out.push_str(")\\z");
    Some(out)
}

/// Whether Java's `Pattern.matches(pattern, uri)` holds; `None` when the pattern is outside the part this knows.
pub fn matches(pattern: &str, uri: &str) -> Option<bool> {
    let written = translated(pattern)?;
    let compiled = fancy_regex::Regex::new(&written).ok()?;
    compiled.is_match(uri).ok()
}

#[cfg(test)]
mod tests {
    use super::{matches, translated};

    #[test]
    fn whole_uris_match_as_in_java() {
        let uri = "file:///work/src/test/java/a/FooTest.java";
        assert_eq!(matches(".*/src/test/.*", uri), Some(true));
        assert_eq!(matches("src/test/.*", uri), Some(false));
        assert_eq!(matches(".*Test\\.java", uri), Some(true));
        assert_eq!(matches(".*/(test|testing)/java/[a-z]+/\\w+\\.java", uri), Some(true));
        assert_eq!(matches(".*/[^/]*Test\\.java$", uri), Some(true));
        assert_eq!(matches("^file:.*?Foo.*", uri), Some(true));
        assert_eq!(matches(".*\\d.*", uri), Some(false));
        assert_eq!(matches(".*\\D{3,}.*", uri), Some(true));
        assert_eq!(matches(".*(a|ab)(c|bcd)?.*", uri), Some(true));
        assert_eq!(matches("", uri), Some(false));
    }

    /// Each answer is `java.util.regex.Pattern.matches` on JDK 21.
    #[test]
    fn backtracking_syntax_matches_as_in_java() {
        let uri = "file:///work/src/test/java/a/FooTest.java";
        assert_eq!(matches("(?!x).*", uri), Some(true));
        assert_eq!(matches("(?<n>a)", uri), Some(false));
        assert_eq!(matches("(a)\\1", uri), Some(false));
        assert_eq!(matches("a*+", uri), Some(false));
        assert_eq!(matches("a++", uri), Some(false));
        assert_eq!(matches("(?i)a", uri), Some(false));
        assert_eq!(matches("\\Qa\\E", uri), Some(false));
        assert_eq!(matches("(?=file:).*Test\\.java", uri), Some(true));
        assert_eq!(matches("(?!file:).*", uri), Some(false));
        assert_eq!(matches(".*(?<=/test/)java/.*", uri), Some(true));
        assert_eq!(matches(".*(?<!src)/test/.*", uri), Some(false));
        assert_eq!(matches("(?>.*)Test\\.java", uri), Some(false));
        assert_eq!(matches(".*+Test\\.java", uri), Some(false));
        assert_eq!(matches(".*?(t)es\\1/.*", uri), Some(true));
        assert_eq!(matches(".*/(?<dir>[a-z]+)/java/.*", uri), Some(true));
        assert_eq!(matches("(?i).*FOOTEST\\.JAVA", uri), Some(true));
        assert_eq!(matches("(?i:FILE):.*", uri), Some(true));
        assert_eq!(matches(".*\\Q/src/test/\\E.*", uri), Some(true));
        assert_eq!(matches(".*\\Q.java", uri), Some(true));
        assert_eq!(matches("(?s).*", uri), Some(true));
        assert_eq!(matches("(?m)file.*", uri), Some(true));
        assert_eq!(matches("(?iu).*footest.*", uri), Some(true));
        assert_eq!(
            matches("f(i)le:///(\\w+)/src/te(s)t/java/a/FooTe\\3t\\.java", uri),
            Some(true)
        );
        assert_eq!(matches(".*(?<x>o)\\k<x>Test.*", uri), Some(true));
        assert_eq!(matches("[a-z]++:.*", uri), Some(true));
        assert_eq!(matches(".{0,5}+:.*", uri), Some(false));
        assert_eq!(matches(".*a{1}+/.*", uri), Some(true));
        assert_eq!(matches("(?:file):.*", uri), Some(true));
    }

    #[test]
    fn syntax_outside_the_known_part_is_refused() {
        for pattern in [
            "\\p{L}",
            "[a&&b]",
            "[[a]]",
            "[]a]",
            "a{2,1}",
            "*a",
            "a**",
            "(a",
            "a)",
            "[a",
            "x{",
            "\\b",
            "\\x41",
            "\\u0041",
            "[z-a]",
            "\\R",
            "[\\d-z]",
            "(?x)a",
            "(?-i)a",
            "(?U)a",
            "(a\\1)",
            "\\1(a)",
            "(a)\\12",
            "(?<n>a\\k<n>)",
            "(?<n>a)(?<n>b)",
            "(?i)\u{e9}",
            "a*?+",
            "(?i)(a)\\1",
            "(?i:(a)\\1)",
            "(?i)(?<n>a)\\k<n>",
            "\\Q\\E{2}.*",
        ] {
            assert_eq!(translated(pattern), None, "{pattern}");
        }
    }
}
