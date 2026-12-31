//! One source file as the source rules read it: its tokens, which bracket closes which, and its methods.
mod frames;
mod member_calls;
mod statements;
#[cfg(test)]
mod tests;
mod walk;

pub use frames::Frame;
pub use member_calls::{MemberCall, is_dot};
pub use statements::{Assignment, Branch, is_relation};
pub use walk::{Step, angle_step};

use crate::java::tokens::{self, Kind, Token};

/// A position in the tokens. Rules look a few tokens before or after one, so it may lie outside of them.
pub type At = isize;

/// The tokens from `from` up to but not including `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: At,
    pub to: At,
}

impl Span {
    pub fn new(from: At, to: At) -> Span {
        Span { from, to }
    }

    pub fn len(self) -> At {
        self.to - self.from
    }

    pub fn has(self, index: At) -> bool {
        index >= self.from && index < self.to
    }
}

pub struct Source<'a> {
    pub kotlin: bool,
    pub tokens: Vec<Token<'a>>,
    /// The other bracket of each bracket, else -1.
    partner: Vec<i32>,
    /// The innermost bracket open around each token, else -1. A closing bracket has the one around its pair.
    opener: Vec<i32>,
    /// The methods with a body, in the order they start.
    pub frames: Vec<Frame<'a>>,
    /// The method each token lies in, else -1.
    frame: Vec<i32>,
}

pub fn index_of(position: usize) -> At {
    At::try_from(position).expect("a token count")
}

impl<'a> Source<'a> {
    pub fn read(text: &'a str, kotlin: bool) -> Source<'a> {
        let tokens = tokens::tokenize(text, kotlin);
        let (partner, opener) = brackets(&tokens);
        let mut source = Source {
            kotlin,
            tokens,
            partner,
            opener,
            frames: Vec::new(),
            frame: Vec::new(),
        };
        source.frames = frames::frames_of(&source);
        source.frame = frames::frame_of_each(&source);
        source
    }

    pub fn len(&self) -> At {
        index_of(self.tokens.len())
    }

    pub fn token(&self, index: At) -> Option<Token<'a>> {
        self.tokens.get(usize::try_from(index).ok()?).copied()
    }

    /// The text of a token, empty outside the tokens.
    pub fn text(&self, index: At) -> &'a str {
        self.token(index).map_or("", |token| token.text)
    }

    pub fn is(&self, index: At, kind: Kind) -> bool {
        self.token(index).is_some_and(|token| token.kind == kind)
    }

    pub fn is_name(&self, index: At) -> bool {
        self.is(index, Kind::Identifier)
    }

    pub fn line(&self, index: At) -> u32 {
        self.token(index).map_or(0, |token| token.line)
    }

    pub fn partner(&self, index: At) -> At {
        read(&self.partner, index)
    }

    pub fn opener(&self, index: At) -> At {
        read(&self.opener, index)
    }

    /// The brackets open around a token, innermost first.
    pub fn openers(&self, index: At) -> impl Iterator<Item = At> + '_ {
        std::iter::successors(Some(self.opener(index)), |open| Some(self.opener(*open))).take_while(|open| *open >= 0)
    }

    /// The method that a token lies in, from its parameters to the end of its body.
    pub fn frame_at(&self, index: At) -> Option<usize> {
        usize::try_from(read(&self.frame, index)).ok()
    }

    /// The tokens of a span, as far as there are any.
    pub fn slice(&self, span: Span) -> &[Token<'a>] {
        let end = self.tokens.len();
        let from = usize::try_from(span.from).unwrap_or(0).min(end);
        let to = usize::try_from(span.to).unwrap_or(0).clamp(from, end);
        &self.tokens[from..to]
    }

    /// The texts of a span's tokens, one after the other.
    pub fn joined(&self, span: Span) -> String {
        self.slice(span).iter().map(|token| token.text).collect()
    }

    pub fn has_text(&self, span: Span, wanted: impl Fn(&str) -> bool) -> bool {
        self.slice(span).iter().any(|token| wanted(token.text))
    }

    /// The first token at or after `from` whose text is wanted.
    pub fn find(&self, from: At, wanted: impl Fn(&str) -> bool) -> Option<At> {
        (from.max(0)..self.len()).find(|index| wanted(self.text(*index)))
    }

    /// Whether a token starts a line that does not go on with the statement of the line before.
    pub fn starts_line(&self, index: At) -> bool {
        let (Some(token), Some(previous)) = (self.token(index), self.token(index - 1)) else {
            return false;
        };
        token.line > previous.line
            && !matches!(
                previous.text,
                "+" | "-" | "*" | "/" | "%" | "&&" | "||" | "?:" | "." | "?." | "(" | "," | "=" | "->" | "&" | "|"
            )
    }
}

fn read(positions: &[i32], index: At) -> At {
    usize::try_from(index)
        .ok()
        .and_then(|index| positions.get(index))
        .map_or(-1, |position| *position as At)
}

/// Any closing bracket closes the innermost open one, whatever its form.
fn brackets(tokens: &[Token]) -> (Vec<i32>, Vec<i32>) {
    let mut partner = vec![-1; tokens.len()];
    let mut opener = vec![-1; tokens.len()];
    let mut stack: Vec<i32> = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let index = i32::try_from(at).expect("fewer than 2 billion tokens");
        opener[at] = stack.last().copied().unwrap_or(-1);
        if token.kind != Kind::Operator {
            continue;
        }
        match token.text {
            "(" | "[" | "{" => stack.push(index),
            ")" | "]" | "}" => {
                if let Some(open) = stack.pop() {
                    partner[usize::try_from(open).expect("a position")] = index;
                    partner[at] = open;
                    opener[at] = stack.last().copied().unwrap_or(-1);
                }
            }
            _ => {}
        }
    }
    (partner, opener)
}
