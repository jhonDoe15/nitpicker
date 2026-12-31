use super::build::{Builder, Op};
use super::{Blank, Break, FORCED, Fill, Indent, ZERO};
use crate::java::formatter::input::Kind;

impl Builder<'_, '_> {
    pub fn placed_comments(&mut self, ops: &[Op]) -> Vec<(usize, Op)> {
        let mut placed = Vec::new();
        for (at, op) in ops.iter().enumerate() {
            let Op::Token {
                token,
                is_real,
                before,
                trailing,
            } = *op
            else {
                continue;
            };
            let opened = ops[..at]
                .iter()
                .rev()
                .take_while(|op| matches!(op, Op::Open(_)))
                .count();
            let closed = ops[at + 1..].iter().take_while(|op| matches!(op, Op::Close)).count();
            let (first, last) = (at - opened, at + closed + 1);
            let last = match is_real && self.is_moved(token) && matches!(ops[..last - 1].last(), Some(Op::Break(_))) {
                true => last - 2,
                false => last,
            };
            if is_real {
                let comments = self.comments_before(token, before);
                placed.extend(comments.into_iter().map(|op| (first, op)));
                placed.extend(self.comments_after(token, trailing).into_iter().map(|op| (last, op)));
            } else {
                placed.extend(self.copied_before(token).into_iter().map(|op| (first, op)));
                placed.extend(self.input.tokens[token].after.iter().map(|tok| (last, Op::Tok(*tok))));
            }
        }
        placed
    }

    /// Whether the comments behind a `+` go before the break in front of it, as palantir-java-format does for those
    /// that say that a string is not translated.
    fn is_moved(&self, token: usize) -> bool {
        let token = &self.input.tokens[token];
        let says_so =
            |tok: &usize| self.input.toks[*tok].kind == Kind::LineComment && self.input.of(*tok).contains("$NON-NLS");
        self.is_palantir && self.input.of(token.tok) == "+" && token.after.iter().any(says_so)
    }

    pub fn comments_before(&mut self, token: usize, indent: Indent) -> Vec<Op> {
        let input = self.input;
        let mut ops = Vec::new();
        let mut newlines = 0;
        let mut last = None;
        for tok in input.tokens[token].before.iter().copied() {
            let kind = input.toks[tok].kind;
            if kind == Kind::Newline {
                newlines += 1;
            }
            if !input.toks[tok].is_comment() {
                continue;
            }
            newlines = 0;
            last = Some(tok);
            let fill = if kind == Kind::LineComment {
                Fill::Forced
            } else {
                Fill::Unified
            };
            ops.push(Op::Break(Break {
                fill,
                flat: "",
                indent,
                ..FORCED
            }));
            ops.push(Op::Tok(tok));
            if kind == Kind::LineComment || input.is_javadoc(tok) {
                ops.push(Op::Break(FORCED));
            }
        }
        let Some(last) = last else {
            return ops;
        };
        if newlines > 1 && !input.is_javadoc(last) {
            self.want(input.tokens[token].tok, Blank::Yes);
        }
        if newlines > 0 {
            ops.push(Op::Break(FORCED));
        } else if input.toks[last].kind == Kind::BlockComment {
            ops.push(Op::Space);
        }
        ops
    }

    pub fn comments_after(&self, token: usize, trailing: Option<Indent>) -> Vec<Op> {
        let input = self.input;
        let mut ops = Vec::new();
        for tok in input.tokens[token]
            .after
            .iter()
            .copied()
            .filter(|tok| input.toks[*tok].is_comment())
        {
            let is_block = input.toks[tok].kind == Kind::BlockComment;
            let breaks = input.is_javadoc(tok) || is_block && trailing.is_some();
            ops.push(match breaks {
                true => Op::Break(Break {
                    indent: trailing.unwrap_or(ZERO),
                    ..FORCED
                }),
                false => Op::Space,
            });
            ops.push(Op::Tok(tok));
            if !is_block || breaks {
                ops.push(Op::Break(FORCED));
            }
        }
        ops
    }

    pub fn copied_before(&self, token: usize) -> Vec<Op> {
        let input = self.input;
        let mut ops = Vec::new();
        let (mut newlines, mut was_comment) = (0, false);
        for tok in input.tokens[token].before.iter().copied() {
            if input.toks[tok].kind == Kind::Newline {
                newlines += 1;
            } else if input.toks[tok].is_comment() {
                newlines = 0;
                was_comment = true;
            }
            if was_comment && newlines > 0 {
                ops.push(Op::Break(FORCED));
            }
            ops.push(Op::Tok(tok));
        }
        ops
    }
}
