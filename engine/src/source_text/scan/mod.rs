mod comments;
mod strings;

use super::is_space;
use super::language::{Language, StringKind};
use super::layout::{Kind, Token};
use crate::typescript::support::numbers::js_number;
use regex::Regex;
use std::sync::LazyLock;

static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A(?:[0-9]|\.[0-9])[\p{L}\p{N}_]*(?:\.[0-9][\p{L}\p{N}_]*)*").expect("regex"));
static EXPONENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\A[+-][0-9][\p{L}\p{N}_]*").expect("regex"));
static FRACTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\A\.[0-9][\p{L}\p{N}_]*").expect("regex"));
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\A[\p{L}\p{N}_$]+").expect("regex"));
static REGEX_LITERAL: LazyLock<Regex> = LazyLock::new(|| {
    let plain = r"[^\\/\[\n]";
    let escape = r"\\[^\n\r\x{2028}\x{2029}]";
    let class = r"\[(?:[^\\\]\n]|\\[^\n\r\x{2028}\x{2029}])*\]";
    Regex::new(&format!(r"\A/(?:{plain}|{escape}|{class})+/\p{{L}}*")).expect("regex")
});
static DECIMAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\A(?:[1-9]|0(?:\z|[^0-9box])|\.)[0-9.e+-]*\z").expect("regex"));

const BEFORE_REGEX: [&str; 14] = [
    "return",
    "typeof",
    "case",
    "do",
    "else",
    "in",
    "instanceof",
    "new",
    "delete",
    "void",
    "throw",
    "yield",
    "await",
    "of",
];

struct Cursor<'a> {
    text: &'a str,
    language: Language,
    at: usize,
    line: usize,
    tokens: Vec<Token>,
    previous: Option<usize>,
}

impl<'a> Cursor<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn push(&mut self, token: Token) {
        let code = token.kind != Kind::Comment;
        self.tokens.push(token);
        if code {
            self.previous = Some(self.tokens.len() - 1);
        }
    }

    fn add(&mut self, kind: Kind, text: String) {
        let line = self.line;
        self.push(Token::new(kind, text, line));
    }

    fn newline(&mut self) -> bool {
        if !self.rest().starts_with('\n') {
            return false;
        }
        self.at += 1;
        self.line += 1;
        true
    }

    fn space(&mut self) -> bool {
        let rest = self.rest();
        let length = rest
            .find(|character| character == '\n' || !is_space(character))
            .unwrap_or(rest.len());
        self.at += length;
        length > 0
    }

    fn continuation(&mut self) -> bool {
        let rest = self.rest();
        let length = match self.language {
            Language::Python if rest.starts_with("\\\n") => 2,
            Language::Python if rest.starts_with("\\\r\n") => 3,
            _ => return false,
        };
        self.add(Kind::Continuation, "\\".to_string());
        self.at += length;
        self.line += 1;
        true
    }

    fn comment(&mut self) -> bool {
        let rest = self.rest();
        if rest.starts_with(self.language.line_comment()) {
            self.commented(&rest[..rest.find('\n').unwrap_or(rest.len())]);
            return true;
        }
        if self.language.has_block_comments() && rest.starts_with("/*") {
            self.commented(&rest[..comments::block_end(rest, self.language == Language::Kotlin)]);
            return true;
        }
        false
    }

    fn commented(&mut self, raw: &str) {
        let start = self.line;
        for (offset, line) in raw.split('\n').enumerate() {
            for text in comments::words(line, offset > 0) {
                self.push(Token::new(Kind::Comment, text, start + offset));
            }
        }
        self.line += raw.matches('\n').count();
        self.at += raw.len();
    }

    fn string(&mut self) -> bool {
        let rest = self.rest();
        let Some((prefix, opener)) = opening(rest, self.language) else {
            return false;
        };
        let mut kind = self.language.string_kind(opener);
        if prefix.contains(['f', 'F', 't', 'T']) {
            kind.interpolation = Some("{");
            kind.doubled_braces = true;
        }
        let end = strings::delimited_end(self.text, self.at + prefix.len() + opener.len(), &kind);
        self.literal(&self.text[self.at..end], prefix, opener, &kind);
        self.at = end;
        true
    }

    fn literal(&mut self, raw: &str, prefix: &str, opener: &str, kind: &StringKind) {
        let text = match self.language.quote_agnostic() && !kind.template {
            true => strings::canonical(raw, prefix, opener, kind),
            false => raw.to_string(),
        };
        if !kind.block && !raw.contains('\n') {
            self.add(Kind::Text, format!("\0s{text}"));
            return;
        }
        let start = self.line;
        for (offset, part) in text.split('\n').enumerate() {
            let mut token = Token::new(Kind::Piece, format!("\0p{part}"), start + offset);
            token.joined = offset > 0;
            token.template = kind.template;
            self.push(token);
        }
        self.line += raw.matches('\n').count();
    }

    fn number(&mut self) -> bool {
        let rest = self.rest();
        let Some(found) = NUMBER.find(rest) else {
            return false;
        };
        let mut length = found.end();
        loop {
            let tail = &rest[length..];
            let after_exponent = rest[..length].ends_with(['e', 'E']);
            let more = EXPONENT
                .find(tail)
                .filter(|_| after_exponent)
                .or_else(|| FRACTION.find(tail));
            match more {
                Some(part) => length += part.end(),
                None => break,
            }
        }
        let text = canonical_number(&rest[..length], self.language);
        self.add(Kind::Number, text);
        self.at += length;
        true
    }

    fn word(&mut self) -> bool {
        let Some(found) = WORD.find(self.rest()) else {
            return false;
        };
        let text = found.as_str().to_string();
        self.at += text.len();
        self.add(Kind::Word, text);
        true
    }

    fn regex(&mut self) -> bool {
        let allowed = self.language == Language::JavaScript && self.rest().starts_with('/') && self.regex_allowed();
        let Some(found) = allowed.then(|| REGEX_LITERAL.find(self.rest())).flatten() else {
            return false;
        };
        let text = found.as_str().to_string();
        self.at += text.len();
        self.add(Kind::Regex, text);
        true
    }

    fn regex_allowed(&self) -> bool {
        let Some(previous) = self.previous.map(|index| &self.tokens[index]) else {
            return true;
        };
        match previous.kind {
            Kind::Word => BEFORE_REGEX.contains(&previous.text.as_str()),
            Kind::Op if previous.text == "}" => previous.line < self.line,
            Kind::Op => !previous.is_op(&[")", "]", "++", "--"]),
            _ => false,
        }
    }

    fn operator(&mut self) {
        let text = self.language.operator(self.rest()).to_string();
        self.at += text.len();
        self.add(Kind::Op, text);
    }
}

pub fn source(text: &str, language: Language) -> Vec<Token> {
    let mut cursor = Cursor {
        text,
        language,
        at: 0,
        line: 1,
        tokens: Vec::new(),
        previous: None,
    };
    while cursor.at < text.len() {
        let read = cursor.newline()
            || cursor.space()
            || cursor.continuation()
            || cursor.comment()
            || cursor.string()
            || cursor.number()
            || cursor.word()
            || cursor.regex();
        if !read {
            cursor.operator();
        }
    }
    cursor.tokens
}

fn opening(rest: &str, language: Language) -> Option<(&str, &'static str)> {
    let longest = match language {
        Language::Python => rest
            .bytes()
            .take(2)
            .take_while(|byte| b"rRbBuUfFtT".contains(byte))
            .count(),
        _ => 0,
    };
    (0..=longest).rev().find_map(|length| {
        let after = &rest[length..];
        let opener = language.openers().iter().find(|opener| after.starts_with(*opener))?;
        Some((&rest[..length], *opener))
    })
}

fn canonical_number(text: &str, language: Language) -> String {
    let lower: String = text
        .to_lowercase()
        .chars()
        .filter(|character| *character != '_')
        .collect();
    if language == Language::JavaScript
        && DECIMAL.is_match(&lower)
        && let Ok(value) = lower.parse::<f64>()
        && value.is_finite()
    {
        return js_number(value);
    }
    text.to_lowercase()
}
