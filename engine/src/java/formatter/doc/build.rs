use super::{Blank, Break, FORCED, Fill, Indent, Opening, Tag, ZERO};
use crate::java::formatter::input::{Input, Kind};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub enum Op {
    Open(Opening),
    Close,
    Token {
        token: usize,
        is_real: bool,
        before: Indent,
        trailing: Option<Indent>,
    },
    Tok(usize),
    Space,
    Break(Break),
}

/// Follows the input's tokens while the syntax is walked. A token that is not the next one of the input marks the
/// text as one the formatter cannot follow.
pub struct Builder<'i, 't> {
    pub input: &'i Input<'t>,
    pub blanks: HashMap<usize, Blank>,
    pub tags: usize,
    pub has_failed: bool,
    pub is_palantir: bool,
    ops: Vec<Op>,
    next: usize,
}

impl<'i, 't> Builder<'i, 't> {
    pub fn new(input: &'i Input<'t>, is_palantir: bool) -> Self {
        Builder {
            input,
            blanks: HashMap::new(),
            tags: 0,
            has_failed: false,
            is_palantir,
            ops: Vec::new(),
            next: 0,
        }
    }

    pub fn tag(&mut self) -> Tag {
        self.tags += 1;
        self.tags - 1
    }

    pub fn peek_at(&self, skip: usize) -> &'t str {
        let token = self.input.tokens.get(self.next + skip);
        token
            .filter(|_| !self.has_failed)
            .map_or("", |token| self.input.of(token.tok))
    }

    pub fn peek(&self) -> &'t str {
        self.peek_at(0)
    }

    /// Whether a line ends behind the last token.
    pub fn is_at_line_end(&self) -> bool {
        let last = self.next.checked_sub(1).map(|last| &self.input.tokens[last]);
        last.is_some_and(|token| {
            token
                .after
                .iter()
                .any(|tok| self.input.toks[*tok].kind == Kind::Newline)
        })
    }

    /// The places of the next tokens for which `wanted` holds.
    pub fn upcoming(&self, wanted: impl Fn(usize) -> bool) -> Vec<usize> {
        let toks = self.input.tokens[self.next..].iter().map(|token| token.tok);
        toks.take_while(|tok| wanted(*tok)).collect()
    }

    pub fn add(&mut self, op: Op) {
        self.ops.push(op);
    }

    pub fn open(&mut self, opening: impl Into<Opening>) {
        self.add(Op::Open(opening.into()));
    }

    pub fn close(&mut self) {
        self.add(Op::Close);
    }

    pub fn space(&mut self) {
        self.add(Op::Space);
    }

    pub fn break_op(&mut self, fill: Fill, flat: &'static str, indent: Indent) {
        self.add(Op::Break(Break {
            fill,
            flat,
            indent,
            ..FORCED
        }));
    }

    pub fn tagged_break(&mut self, fill: Fill, flat: &'static str, tag: Tag) {
        self.add(Op::Break(Break {
            fill,
            flat,
            tag: Some(tag),
            ..FORCED
        }));
    }

    pub fn unified(&mut self, flat: &'static str) {
        self.break_op(Fill::Unified, flat, ZERO);
    }

    pub fn fill(&mut self, flat: &'static str) {
        self.break_op(Fill::Independent, flat, ZERO);
    }

    pub fn forced(&mut self) {
        self.add(Op::Break(FORCED));
    }

    pub fn token(&mut self, text: &str, before: Indent, trailing: Option<Indent>) {
        if self.peek() == text && !self.has_failed {
            self.add(Op::Token {
                token: self.next,
                is_real: true,
                before,
                trailing,
            });
            self.next += 1;
        } else {
            self.has_failed = true;
        }
    }

    /// Takes a token that the syntax does not tell about, when it is there.
    pub fn guess(&mut self, text: &str) {
        if self.peek() == text {
            self.token(text, ZERO, None);
        }
    }

    pub fn blank(&mut self, wanted: Blank) {
        let Some(token) = self.input.tokens.get(self.next) else {
            return;
        };
        let first = token.before.iter().find(|tok| self.input.toks[**tok].index.is_some());
        self.want(first.copied().unwrap_or(token.tok), wanted);
    }

    pub fn want(&mut self, tok: usize, wanted: Blank) {
        let index = self.input.toks[tok].index.unwrap_or_default();
        let merged = match self.blanks.remove(&index) {
            Some(earlier) => earlier.merged(wanted),
            None => wanted,
        };
        self.blanks.insert(index, merged);
    }

    /// The end of the text: what is left is the last, empty token with the comments before it.
    pub fn drain(&mut self) {
        while self.next < self.input.tokens.len() {
            self.has_failed |= self.input.toks[self.input.tokens[self.next].tok].kind != Kind::End;
            self.add(Op::Token {
                token: self.next,
                is_real: false,
                before: ZERO,
                trailing: None,
            });
            self.next += 1;
        }
    }

    /// The operations with the comments in their places. A space or a plain break behind a forced break goes.
    pub fn finished(&mut self) -> Vec<Op> {
        let ops = std::mem::take(&mut self.ops);
        let mut placed = self.placed_comments(&ops);
        placed.sort_by_key(|(at, _)| *at);
        let mut comments = placed.into_iter().peekable();
        let mut result = Vec::with_capacity(ops.len() * 2);
        let mut is_after_forced = false;
        for at in 0..=ops.len() {
            while let Some((_, op)) = comments.next_if(|(place, _)| *place == at) {
                if !(is_after_forced && matches!(op, Op::Space)) {
                    result.push(op);
                    is_after_forced = is_forced(op);
                }
            }
            let Some(op) = ops.get(at).copied() else {
                break;
            };
            let is_plain = matches!(
                op,
                Op::Break(Break {
                    flat: " ",
                    indent: ZERO,
                    ..
                })
            );
            if is_after_forced && (matches!(op, Op::Space) || is_plain) {
                continue;
            }
            result.push(op);
            if !matches!(op, Op::Open(_)) {
                is_after_forced = is_forced(op);
            }
        }
        result
    }
}

fn is_forced(op: Op) -> bool {
    matches!(op, Op::Break(Break { fill: Fill::Forced, .. }))
}
