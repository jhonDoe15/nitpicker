//! The text as the formatter follows it: toks, the numbered ones with their place, and tokens, each with the comments
//! and white space that belong to it.
mod lexer;
mod literals;
pub mod newlines;

pub use lexer::Kind;
use lexer::Piece;
pub use literals::is_number;
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug)]
pub struct Tok {
    /// The number of a token or comment.
    pub index: Option<usize>,
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

impl Tok {
    pub fn is_token(self) -> bool {
        !(self.is_comment() || matches!(self.kind, Kind::Newline | Kind::Space))
    }

    pub fn is_comment(self) -> bool {
        matches!(self.kind, Kind::LineComment | Kind::BlockComment)
    }
}

/// A token's tok and the ranges of the toks before and after it, as places in `Input::toks`.
pub struct Token {
    pub tok: usize,
    pub before: Vec<usize>,
    pub after: Vec<usize>,
}

pub struct Input<'t> {
    pub text: &'t str,
    pub toks: Vec<Tok>,
    pub tokens: Vec<Token>,
    /// The first number and the one behind the last on each line.
    lines: Vec<Option<(usize, usize)>>,
    pub line_count: usize,
    /// Whether a comment that starts with `/***` is Javadoc too, as palantir-java-format has it.
    has_starred_javadoc: bool,
}

fn is_parameter_comment(text: &str) -> bool {
    static SHAPE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^/\*[A-Za-z0-9 \t\n\x0B\x0C\r_\-]+=[ \t\n\x0B\x0C\r]*\*/$").expect("pattern"));
    text.starts_with("/*") && SHAPE.is_match(text)
}

const OPERATORS: [&str; 25] = [
    ">>>=", "<<=", ">>=", ">>>", "...", "->", "::", "++", "--", "&&", "||", "==", "<=", ">=", "!=", "<<", ">>", "+=",
    "-=", "*=", "/=", "&=", "|=", "^=", "%=",
];

/// The number of signs in the operator that a text starts with.
fn operator(text: &str) -> usize {
    OPERATORS
        .iter()
        .find(|operator| text.starts_with(**operator))
        .map_or(1, |operator| operator.len())
}

fn numbered(pieces: Vec<Piece>) -> Vec<Tok> {
    let mut next = 0;
    let number = |Piece { kind, start, end }| {
        let mut tok = Tok {
            index: None,
            kind,
            start,
            end,
        };
        if !matches!(kind, Kind::Newline | Kind::Space) {
            tok.index = Some(next);
            next += 1;
        }
        tok
    };
    pieces.into_iter().map(number).collect()
}

impl<'t> Input<'t> {
    pub fn new(text: &'t str) -> Option<Self> {
        Self::read(text, false)
    }

    pub fn read(text: &'t str, has_starred_javadoc: bool) -> Option<Self> {
        let toks = numbered(lexer::pieces(text)?);
        let line_count = newlines::lines(text).len();
        let mut input = Input {
            text,
            toks,
            tokens: Vec::new(),
            lines: Vec::new(),
            line_count,
            has_starred_javadoc,
        };
        input.tokens = input.attached();
        input.lines = input.numbers_by_line();
        Some(input)
    }

    pub fn of(&self, tok: usize) -> &'t str {
        &self.text[self.toks[tok].start..self.toks[tok].end]
    }

    pub fn is_javadoc(&self, tok: usize) -> bool {
        let text = self.of(tok);
        text.starts_with("/**") && (self.has_starred_javadoc || !text.starts_with("/***")) && text.len() > 4
    }

    pub fn is_parameter_comment(&self, tok: usize) -> bool {
        self.toks[tok].kind == Kind::BlockComment && is_parameter_comment(self.of(tok))
    }

    pub fn line_range(&self, line: usize) -> Option<(usize, usize)> {
        self.lines.get(line).copied().flatten()
    }

    fn numbers_by_line(&self) -> Vec<Option<(usize, usize)>> {
        let mut lines: Vec<Option<(usize, usize)>> = Vec::new();
        let mut line = 0;
        for tok in &self.toks {
            let first = line;
            if tok.kind == Kind::Newline {
                line += 1;
            } else if tok.end > tok.start {
                line += newlines::count(&self.text[tok.start..tok.end]);
            }
            let Some(index) = tok.index else {
                continue;
            };
            lines.resize(lines.len().max(line + 1), None);
            for range in &mut lines[first..=line] {
                *range = Some((range.map_or(index, |(low, _)| low), index + 1));
            }
        }
        lines
    }

    /// Passes the line breaks behind a comment that names a parameter; they belong to nothing.
    fn behind_parameter_comment(&self, mut at: usize) -> usize {
        while self.toks[at].kind == Kind::Newline {
            at += 1;
        }
        at
    }

    fn attached(&self) -> Vec<Token> {
        let toks = &self.toks;
        let mut tokens = Vec::new();
        let mut before = Vec::new();
        let mut at = 0;
        while at < toks.len() {
            while !toks[at].is_token() {
                before.push(at);
                at += 1;
                if self.is_parameter_comment(at - 1) {
                    at = self.behind_parameter_comment(at);
                }
            }
            let tok = at;
            at += 1;
            let mut after = Vec::new();
            let mut next_before = Vec::new();
            while at < toks.len() && !toks[at].is_token() {
                let is_block = toks[at].kind == Kind::BlockComment;
                if is_block && matches!(self.of(tok), "(" | "<" | ".") || self.of(tok) == ";" && self.is_javadoc(at) {
                    break;
                }
                if self.is_parameter_comment(at) {
                    next_before.push(at);
                    at = self.behind_parameter_comment(at + 1);
                    break;
                }
                after.push(at);
                at += 1;
                if self.of(at - 1).contains(['\r', '\n']) {
                    break;
                }
            }
            tokens.push(Token {
                tok,
                before: std::mem::replace(&mut before, next_before),
                after,
            });
        }
        tokens
    }

    /// Whether the original writes what follows the last token as it writes other places: it adds a line before a
    /// comment behind a last `};`, and palantir-java-format loses count of its lines there when they hold a tab.
    pub fn is_plain_end(&self, is_palantir: bool) -> bool {
        let last = self.tokens.iter().rev().filter(|token| self.of(token.tok) != "");
        let last: Vec<usize> = last.map(|token| token.tok).take(2).collect();
        let end = last.first().map_or(0, |tok| self.toks[*tok].end);
        let has_comment = self.toks.iter().any(|tok| tok.start >= end && tok.is_comment());
        let is_stray = last.len() == 2 && self.of(last[0]) == ";" && self.of(last[1]) == "}";
        !(is_stray && has_comment || is_palantir && self.text[end..].contains(['\t', '\u{c}']))
    }

    /// The first and last numbered tok of a token, its comments included.
    pub fn ends(&self, token: &Token) -> (usize, usize) {
        let is_numbered = |tok: &&usize| self.toks[**tok].index.is_some();
        let first = token.before.iter().find(is_numbered).copied();
        let last = token.after.iter().rev().find(is_numbered).copied();
        (first.unwrap_or(token.tok), last.unwrap_or(token.tok))
    }

    /// The token whose text, from its first to its last comment, covers a place in the text.
    pub fn token_at(&self, position: usize) -> Option<&Token> {
        let start = |token: &Token| self.toks[self.ends(token).0].start;
        let behind = self.tokens.partition_point(|token| start(token) <= position);
        let token = &self.tokens[behind.checked_sub(1)?];
        let last = self.toks[self.ends(token).1];
        (position < last.end || last.start == last.end && position == last.start).then_some(token)
    }

    /// The column of a tok, as the formatter counts it: an operator of several signs counts all of them for each.
    pub fn column(&self, position: usize) -> usize {
        let start = self.text[..position].rfind(['\r', '\n']).map_or(0, |at| at + 1);
        let line = &self.text[start..position];
        let first = self.toks.partition_point(|tok| tok.start < start);
        let mut extra = 0;
        let mut at = first;
        while at < self.toks.len() && self.toks[at].start < position {
            let length = if self.toks[at].kind == Kind::Sign {
                operator(&self.text[self.toks[at].start..])
            } else {
                1
            };
            extra += length * (length - 1);
            at += length;
        }
        newlines::width(line) + extra
    }
}
