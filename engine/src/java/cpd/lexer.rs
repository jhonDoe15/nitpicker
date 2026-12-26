//! The tokens of PMD's Java grammar (`Java.jj`, the lexer part), over the translated text: longest match, keywords
//! before identifiers, comments and whitespace as special tokens, and every `>` its own token (`>>` and `>>>` give
//! a `>` that spans them all, then the lexer goes on one character later, as PMD's lexer backs up).
use super::letters::{continues_identifier, starts_identifier};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Identifier,
    Integer,
    Float,
    Character,
    String,
    TextBlock,
    Keyword,
    Operator,
}

pub struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    /// The comments between the token before and this one.
    pub comments: std::ops::Range<usize>,
}

pub struct Comment {
    pub start: usize,
    pub end: usize,
    pub single_line: bool,
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub comments: Vec<Comment>,
}

/// Where PMD's lexer stops: `fail` is the first character no token can take (the text length when the file ends
/// first), `token` where the token began, `attempt` where the lexer's last try began (inside a text block, the
/// escape), `state` the name of PMD's lexical state.
#[derive(Clone, Copy)]
pub struct Stop {
    pub fail: usize,
    pub token: usize,
    pub attempt: usize,
    pub state: &'static str,
}

/// A file PMD's lexer stops in: the tokens and comments before the stop, and the stop.
pub struct Stopped {
    pub before: Lexed,
    pub stop: Stop,
}

const DEFAULT: &str = "DEFAULT";
const IN_TEXT_BLOCK: &str = "IN_TEXT_BLOCK_LITERAL";

fn in_default(at: usize, fail: usize) -> Stop {
    Stop {
        fail,
        token: at,
        attempt: at,
        state: DEFAULT,
    }
}

fn comment_state(text: &[u16], at: usize) -> &'static str {
    let formal = is(text, at, "/**") && text.get(at + 3).is_some_and(|&next| next != u16::from(b'/'));
    if formal {
        "IN_FORMAL_COMMENT"
    } else {
        "IN_MULTI_LINE_COMMENT"
    }
}

const KEYWORDS: &[&str] = &[
    "abstract",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
    "strictfp",
];

const OPERATORS: &[&str] = &[
    ">>>=", "<<=", ">>=", "...", ">>>", "==", "<=", ">=", "!=", "||", "&&", "++", "--", "<<", "+=", "-=", "*=", "/=",
    "&=", "|=", "^=", "%=", "->", "::", ">>", "(", ")", "{", "}", "[", "]", ";", ",", ".", "@", "=", "<", "!", "~",
    "?", ":", "+", "-", "*", "/", "&", "|", "^", "%", ">",
];

fn unit(text: &[u16], at: usize) -> u16 {
    text.get(at).copied().unwrap_or(0xffff)
}

fn is(text: &[u16], at: usize, ascii: &str) -> bool {
    ascii
        .bytes()
        .enumerate()
        .all(|(offset, byte)| text.get(at + offset) == Some(&u16::from(byte)))
}

fn ascii(text: &[u16], at: usize) -> Option<u8> {
    text.get(at).and_then(|&unit| u8::try_from(unit).ok())
}

fn whitespace(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09 | 0x0c | 0x0a | 0x0d)
}

/// `Err` on a lexical error: PMD reports the file and leaves it out.
pub fn lex(text: &[u16]) -> Result<Lexed, Box<Stopped>> {
    let mut tokens = Vec::new();
    let mut comments = Vec::new();
    let mut first_comment = 0;
    let mut at = 0;
    while at < text.len() {
        let here = unit(text, at);
        if whitespace(here) {
            while at < text.len() && whitespace(text[at]) {
                at += 1;
            }
            continue;
        }
        if is(text, at, "//") {
            let mut end = at + 2;
            while end < text.len() && text[end] != 0x0a && text[end] != 0x0d {
                end += 1;
            }
            if is(text, end, "\r\n") {
                end += 2;
            } else if end < text.len() {
                end += 1;
            }
            comments.push(Comment {
                start: at,
                end,
                single_line: true,
            });
            at = end;
            continue;
        }
        if is(text, at, "/*") {
            let Some(close) = (at + 2..text.len()).find(|&end| is(text, end, "*/")) else {
                let end = text.len();
                let stop = Stop {
                    fail: end,
                    token: end,
                    attempt: end,
                    state: comment_state(text, at),
                };
                return Err(Box::new(stopped(tokens, comments, stop)));
            };
            comments.push(Comment {
                start: at,
                end: close + 2,
                single_line: false,
            });
            at = close + 2;
            continue;
        }
        let (kind, length, next) = match token_at(text, at) {
            Ok(found) => found,
            Err(stop) => return Err(Box::new(stopped(tokens, comments, stop))),
        };
        tokens.push(Token {
            kind,
            start: at,
            end: at + length,
            comments: first_comment..comments.len(),
        });
        first_comment = comments.len();
        at = next;
    }
    Ok(Lexed { tokens, comments })
}

fn stopped(tokens: Vec<Token>, comments: Vec<Comment>, stop: Stop) -> Stopped {
    Stopped {
        before: Lexed { tokens, comments },
        stop,
    }
}

fn token_at(text: &[u16], at: usize) -> Result<(Kind, usize, usize), Stop> {
    let here = unit(text, at);
    if starts_identifier(here) {
        let mut end = at + 1;
        while end < text.len() && continues_identifier(text[end]) {
            end += 1;
        }
        let word: String = text[at..end]
            .iter()
            .map(|&unit| char::from_u32(u32::from(unit)).unwrap_or('\u{fffd}'))
            .collect();
        let kind = if KEYWORDS.contains(&word.as_str()) {
            Kind::Keyword
        } else {
            Kind::Identifier
        };
        return Ok((kind, end - at, end));
    }
    if let Some((kind, length)) = super::numbers::literal(text, at) {
        return Ok((kind, length, at + length));
    }
    if here == u16::from(b'\'') {
        let length = character(text, at).map_err(|fail| in_default(at, fail))?;
        return Ok((Kind::Character, length, at + length));
    }
    if here == u16::from(b'"') {
        if let Some(block) = text_block(text, at) {
            let length = block?;
            return Ok((Kind::TextBlock, length, at + length));
        }
        let length = string(text, at).map_err(|fail| in_default(at, fail))?;
        return Ok((Kind::String, length, at + length));
    }
    let operator = OPERATORS
        .iter()
        .filter(|operator| is(text, at, operator))
        .map(|operator| operator.len())
        .max();
    let operator = operator.ok_or(in_default(at, at))?;
    let gt_run = matches!(&text[at..at + operator], [0x3e, 0x3e] | [0x3e, 0x3e, 0x3e]);
    Ok((Kind::Operator, operator, if gt_run { at + 1 } else { at + operator }))
}

/// The character at `at`, or the end of the text when the file ends there.
fn reached(text: &[u16], at: usize) -> usize {
    at.min(text.len())
}

/// The length of `STRING_ESCAPE` at `at` (a backslash), longest alternative; `Err` with the character it fails on.
fn escape(text: &[u16], at: usize) -> Result<usize, usize> {
    let octal = |offset: usize| ascii(text, at + offset).is_some_and(|byte| (b'0'..=b'7').contains(&byte));
    match ascii(text, at + 1).ok_or(reached(text, at + 1))? {
        b'n' | b't' | b'b' | b'r' | b'f' | b's' | b'\\' | b'\'' | b'"' => Ok(2),
        b'0'..=b'3' if octal(2) && octal(3) => Ok(4),
        b'0'..=b'7' if octal(2) => Ok(3),
        b'0'..=b'7' => Ok(2),
        _ => Err(at + 1),
    }
}

/// The length of the character literal at `at`; `Err` with the character PMD's lexer fails on.
fn character(text: &[u16], at: usize) -> Result<usize, usize> {
    let body = match *text.get(at + 1).ok_or(text.len())? {
        0x5c => escape(text, at + 1)?,
        0x27 | 0x0a | 0x0d => return Err(at + 1),
        _ => 1,
    };
    let close = at + 1 + body;
    if close >= text.len() {
        return Err(text.len());
    }
    if text[close] == 0x27 { Ok(body + 2) } else { Err(close) }
}

fn string(text: &[u16], at: usize) -> Result<usize, usize> {
    let mut end = at + 1;
    loop {
        match *text.get(end).ok_or(text.len())? {
            0x22 => return Ok(end + 1 - at),
            0x5c => end += escape(text, end)?,
            0x0a | 0x0d => return Err(end),
            _ => end += 1,
        }
    }
}

/// `None` when no text block opens at `at`; `Some(Err)` when one opens and is not closed or holds a bad escape.
fn text_block(text: &[u16], at: usize) -> Option<Result<usize, Stop>> {
    if !is(text, at, "\"\"\"") {
        return None;
    }
    let mut end = at + 3;
    while matches!(unit(text, end), 0x20 | 0x09 | 0x0c) {
        end += 1;
    }
    match unit(text, end) {
        0x0a => end += 1,
        0x0d => end += if unit(text, end + 1) == 0x0a { 2 } else { 1 },
        _ => return None,
    }
    Some(text_block_end(text, at, end).map(|close| close - at))
}

fn text_block_end(text: &[u16], at: usize, mut end: usize) -> Result<usize, Stop> {
    let stop = |fail: usize, attempt: usize| Stop {
        fail,
        token: at,
        attempt,
        state: IN_TEXT_BLOCK,
    };
    loop {
        if is(text, end, "\"\"\"") {
            return Ok(end + 3);
        }
        match *text.get(end).ok_or(stop(text.len(), text.len()))? {
            0x5c => match unit(text, end + 1) {
                0x0a => end += 2,
                0x0d => end += if unit(text, end + 2) == 0x0a { 3 } else { 2 },
                _ => end += escape(text, end).map_err(|fail| stop(fail, end))?,
            },
            _ => end += 1,
        }
    }
}
