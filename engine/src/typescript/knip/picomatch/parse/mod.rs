//! picomatch 4.0.7's `parse`: a glob into the source of a JavaScript regular expression, token by token as
//! picomatch writes it, so the source is the same string picomatch builds.
use super::{Options, chars};
use extglob::Extglob;

mod extglob;
mod marks;
mod risk;
mod symbols;

pub use risk::js_trim;

pub const STAR: &str = "[^/]*?";
pub const ONE_CHAR: &str = "(?=.)";
pub(super) const NO_DOT: &str = "(?!\\.)";
pub(super) const NO_DOT_SLASH: &str = "(?!\\.{0,1}(?:\\/|$))";
pub(super) const NO_DOTS_SLASH: &str = "(?!\\.{1,2}(?:\\/|$))";
pub(super) const QMARK: &str = "[^/]";
pub(super) const QMARK_NO_DOT: &str = "[^.\\/]";

#[derive(Clone, Default)]
pub struct Token {
    pub kind: &'static str,
    pub value: String,
    pub output: Option<String>,
    pub prev: usize,
    pub star: bool,
    pub posix: bool,
    pub extglob: bool,
    pub comma: bool,
    pub dots: bool,
    pub output_index: usize,
    pub tokens_index: usize,
}

impl Token {
    pub fn new(kind: &'static str, value: &str, output: Option<&str>) -> Token {
        Token {
            kind,
            value: value.to_string(),
            output: output.map(str::to_string),
            ..Token::default()
        }
    }

    fn text(&self) -> &str {
        self.output.as_deref().unwrap_or(&self.value)
    }
}

pub struct Parser {
    pub opts: Options,
    pub input: Vec<char>,
    pub index: isize,
    pub start: isize,
    pub output: String,
    pub backtrack: bool,
    pub negated: bool,
    pub brackets: i32,
    pub braces: i32,
    pub parens: i32,
    pub quotes: i32,
    pub arena: Vec<Token>,
    pub tokens: Vec<usize>,
    pub extglobs: Vec<Extglob>,
    pub brace_stack: Vec<usize>,
    pub stack: Vec<&'static str>,
    pub prev: usize,
    pub star: String,
}

/// `parse(input, options).output` and `negated`; `None` for what this port does not cover.
pub fn parse(input: &str, opts: Options) -> Option<(String, bool)> {
    let input = match input {
        "***" => "*",
        "**/**" | "**/**/**" => "**",
        other => other,
    };
    if input.chars().count() > 65536 {
        return None;
    }
    let input = input.strip_prefix("./").unwrap_or(input);
    if opts.fastpaths && !fast_excluded(input) {
        return Some((super::fast::simple(input, opts), false));
    }
    let mut parser = Parser {
        opts,
        input: input.chars().collect(),
        index: -1,
        start: 0,
        output: String::new(),
        backtrack: false,
        negated: false,
        brackets: 0,
        braces: 0,
        parens: 0,
        quotes: 0,
        arena: vec![Token::new("bos", "", Some(""))],
        tokens: vec![0],
        extglobs: Vec::new(),
        brace_stack: Vec::new(),
        stack: Vec::new(),
        prev: 0,
        star: STAR.to_string(),
    };
    parser.run()?;
    Some((parser.output, parser.negated))
}

fn fast_excluded(input: &str) -> bool {
    input.starts_with(['*', '!']) || input.contains(['/', '(', ')', '[', ']', '{', '}', '"'])
}

impl Parser {
    pub fn len(&self) -> isize {
        self.input.len() as isize
    }

    pub fn eos(&self) -> bool {
        self.index == self.len() - 1
    }

    pub fn peek(&self, n: isize) -> Option<char> {
        let at = self.index + n;
        if at < 0 {
            None
        } else {
            self.input.get(at as usize).copied()
        }
    }

    pub fn advance(&mut self) -> Option<char> {
        self.index += 1;
        self.input.get(self.index as usize).copied()
    }

    pub fn remaining(&self) -> String {
        let from = (self.index + 1).max(0) as usize;
        self.input
            .get(from..)
            .map(|rest| rest.iter().collect())
            .unwrap_or_default()
    }

    pub fn prev(&self) -> &Token {
        &self.arena[self.prev]
    }

    pub fn prev_mut(&mut self) -> &mut Token {
        &mut self.arena[self.prev]
    }

    pub fn append_text(&mut self, text: &str) {
        self.output.push_str(text);
    }

    pub fn increment(&mut self, kind: &'static str) {
        *self.counter(kind) += 1;
        self.stack.push(kind);
    }

    pub fn decrement(&mut self, kind: &'static str) {
        *self.counter(kind) -= 1;
        self.stack.pop();
    }

    fn counter(&mut self, kind: &'static str) -> &mut i32 {
        match kind {
            "parens" => &mut self.parens,
            "braces" => &mut self.braces,
            _ => &mut self.brackets,
        }
    }

    /// picomatch's `push`; answers the arena index of the token (or the text token it joined).
    pub fn push(&mut self, mut token: Token) -> usize {
        if self.prev().kind == "globstar" {
            let is_brace = self.braces > 0 && (token.kind == "comma" || token.kind == "brace");
            let is_extglob =
                token.extglob || (!self.extglobs.is_empty() && (token.kind == "pipe" || token.kind == "paren"));
            if token.kind != "slash" && token.kind != "paren" && !is_brace && !is_extglob {
                let cut = self.prev().text().encode_utf16().count();
                chars::cut(&mut self.output, cut);
                let star = self.star.clone();
                let prev = self.prev_mut();
                prev.kind = "star";
                prev.value = "*".to_string();
                prev.output = Some(star.clone());
                self.output.push_str(&star);
            }
        }
        if let Some(extglob) = self.extglobs.last_mut()
            && token.kind != "paren"
        {
            extglob.inner.push_str(&token.value);
        }
        if !token.value.is_empty() || token.output.as_deref().is_some_and(|output| !output.is_empty()) {
            let text = token.text().to_string();
            self.output.push_str(&text);
        }
        if self.prev().kind == "text" && token.kind == "text" {
            let value = token.value.clone();
            let prev = self.prev_mut();
            let base = match &prev.output {
                Some(output) if !output.is_empty() => output.clone(),
                _ => prev.value.clone(),
            };
            prev.output = Some(base + &value);
            prev.value.push_str(&value);
            return self.prev;
        }
        token.prev = self.prev;
        self.arena.push(token);
        let id = self.arena.len() - 1;
        self.tokens.push(id);
        self.prev = id;
        id
    }

    fn negate(&mut self) -> bool {
        let mut count = 1;
        while self.peek(1) == Some('!') && (self.peek(2) != Some('(') || self.peek(3) == Some('?')) {
            self.advance();
            self.start += 1;
            count += 1;
        }
        if count % 2 == 0 {
            return false;
        }
        self.negated = true;
        self.start += 1;
        true
    }

    fn run(&mut self) -> Option<()> {
        while !self.eos() {
            let Some(value) = self.advance() else { break };
            if value == '\0' {
                continue;
            }
            let mut value = value.to_string();
            if value == "\\" {
                let next = self.peek(1);
                if next == Some('/') || next == Some('.') || next == Some(';') {
                    continue;
                }
                let Some(_) = next else {
                    value.push('\\');
                    self.push(Token::new("text", &value, None));
                    continue;
                };
                let rest = self.remaining();
                let slashes = rest.chars().take_while(|char| *char == '\\').count();
                if slashes > 2 {
                    self.index += slashes as isize;
                    if slashes % 2 != 0 {
                        value.push('\\');
                    }
                }
                if let Some(char) = self.advance() {
                    value.push(char);
                }
                if self.brackets == 0 {
                    self.push(Token::new("text", &value, None));
                    continue;
                }
            }
            if self.brackets > 0 && (value != "]" || self.prev().value == "[" || self.prev().value == "[^") {
                self.in_bracket(value);
                continue;
            }
            if self.quotes == 1 && value != "\"" {
                let escaped = chars::escape_regex(&value);
                self.prev_mut().value.push_str(&escaped);
                self.append_text(&escaped);
                continue;
            }
            if value == "\"" {
                self.quotes = if self.quotes == 1 { 0 } else { 1 };
                continue;
            }
            self.symbol(value)?;
        }
        self.finish();
        Some(())
    }

    fn finish(&mut self) {
        while self.brackets > 0 {
            self.output = chars::escape_last(&self.output, '[', None);
            self.decrement("brackets");
        }
        while self.parens > 0 {
            self.output = chars::escape_last(&self.output, '(', None);
            self.decrement("parens");
        }
        while self.braces > 0 {
            self.output = chars::escape_last(&self.output, '{', None);
            self.decrement("braces");
        }
        if self.prev().kind == "star" || self.prev().kind == "bracket" {
            self.push(Token::new("maybe_slash", "", Some("\\/?")));
        }
        if self.backtrack {
            let mut output = String::new();
            for &id in &self.tokens {
                output.push_str(self.arena[id].text());
            }
            self.output = output;
        }
    }
}
