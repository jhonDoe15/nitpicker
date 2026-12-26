//! The values an attribute selector compares with: quoted strings, numbers, bare names, `type(...)` and regular
//! expressions, read as esquery 1.7.0's grammar reads them.
use super::Parser;
use crate::typescript::rules::esquery::AttrValue;

impl Parser {
    pub(super) fn string(&mut self) -> Option<AttrValue> {
        let quote = self.peek().filter(|c| *c == '"' || *c == '\'')?;
        self.at += 1;
        let mut raw = String::new();
        loop {
            match self.peek()? {
                c if c == quote => break,
                '\\' => {
                    raw.push('\\');
                    raw.push(*self.chars.get(self.at + 1)?);
                    self.at += 2;
                }
                c => {
                    raw.push(c);
                    self.at += 1;
                }
            }
        }
        self.at += 1;
        Some(AttrValue::Text(unescape(&raw)))
    }

    pub(super) fn number(&mut self) -> Option<AttrValue> {
        let leading = self.backtrack(|parser| {
            let start = parser.at;
            while parser.peek().is_some_and(|c| c.is_ascii_digit()) {
                parser.at += 1;
            }
            parser
                .eat(".")
                .then(|| parser.chars[start..parser.at].iter().collect::<String>())
        });
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        if self.at == start {
            return None;
        }
        let digits: String = self.chars[start..self.at].iter().collect();
        let text = format!("{}{digits}", leading.unwrap_or_default());
        Some(AttrValue::Number(text.parse().ok()?))
    }

    pub(super) fn path(&mut self) -> Option<AttrValue> {
        self.name().map(AttrValue::Text)
    }

    pub(super) fn type_value(&mut self) -> Option<AttrValue> {
        self.eat("type(").then_some(())?;
        self.spaces();
        let start = self.at;
        while self.peek().is_some_and(|c| c != ' ' && c != ')') {
            self.at += 1;
        }
        let name: String = self.chars[start..self.at].iter().collect();
        self.spaces();
        (!name.is_empty() && self.eat(")")).then_some(AttrValue::Type(name))
    }

    pub(super) fn regex(&mut self) -> Option<AttrValue> {
        self.eat("/").then_some(())?;
        let mut pattern = String::new();
        loop {
            match self.peek()? {
                '/' => break,
                '\\' => pattern.push_str(&self.escape()?),
                '[' => pattern.push_str(&self.character_class()?),
                c => {
                    pattern.push(c);
                    self.at += 1;
                }
            }
        }
        if pattern.is_empty() {
            return None;
        }
        self.at += 1;
        let start = self.at;
        while self.peek().is_some_and(|c| "imsu".contains(c)) {
            self.at += 1;
        }
        let flags: String = self.chars[start..self.at].iter().collect();
        Some(AttrValue::Regex { pattern, flags })
    }

    pub(super) fn escape(&mut self) -> Option<String> {
        let next = *self.chars.get(self.at + 1)?;
        self.at += 2;
        Some(format!("\\{next}"))
    }

    pub(super) fn character_class(&mut self) -> Option<String> {
        let start = self.at;
        self.at += 1;
        let mut text = String::from("[");
        loop {
            match self.peek() {
                Some(']') => break,
                Some('\\') => text.push_str(&self.escape()?),
                Some(c) => {
                    text.push(c);
                    self.at += 1;
                }
                None => {
                    self.at = start;
                    return None;
                }
            }
        }
        self.at += 1;
        text.push(']');
        Some(text)
    }
}

fn unescape(raw: &str) -> String {
    let mut text = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
            continue;
        }
        match chars.next() {
            Some('b') => text.push('\u{8}'),
            Some('f') => text.push('\u{c}'),
            Some('n') => text.push('\n'),
            Some('r') => text.push('\r'),
            Some('t') => text.push('\t'),
            Some('v') => text.push('\u{b}'),
            Some(other @ ('\n' | '\r' | '\u{2028}' | '\u{2029}')) => {
                text.push('\\');
                text.push(other);
            }
            Some(other) => text.push(other),
            None => text.push('\\'),
        }
    }
    text
}
