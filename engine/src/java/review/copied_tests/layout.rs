//! The brackets, depths and annotations of a test file.
use crate::java::tokens::{Kind, Token};

pub struct Layout<'t, 'a> {
    pub tokens: &'t [Token<'a>],
    /// The closing bracket of each opening one.
    close: Vec<Option<usize>>,
    /// How many brackets are open at each token.
    pub depth: Vec<usize>,
    /// The innermost brace that holds each token and is closed after it.
    block: Vec<Option<usize>>,
    /// The tokens that belong to an annotation.
    covered: Vec<bool>,
}

impl<'t, 'a> Layout<'t, 'a> {
    pub fn read(tokens: &'t [Token<'a>]) -> Layout<'t, 'a> {
        let mut close = vec![None; tokens.len()];
        let mut depth = Vec::with_capacity(tokens.len());
        let mut stack: Vec<usize> = Vec::new();
        for (at, token) in tokens.iter().enumerate() {
            if matches!(token.text, ")" | "}" | "]")
                && let Some(open) = stack.pop()
            {
                close[open] = Some(at);
            }
            depth.push(stack.len());
            if matches!(token.text, "(" | "{" | "[") {
                stack.push(at);
            }
        }
        let mut layout = Layout {
            tokens,
            block: blocks(tokens, &close),
            close,
            depth,
            covered: Vec::new(),
        };
        layout.covered = layout.annotated();
        layout
    }

    pub fn text(&self, at: usize) -> &'a str {
        self.tokens.get(at).map_or("", |token| token.text)
    }

    pub fn close(&self, open: usize) -> Option<usize> {
        self.close.get(open).copied().flatten()
    }

    pub fn block(&self, at: usize) -> Option<usize> {
        self.block[at]
    }

    fn annotated(&self) -> Vec<bool> {
        let mut covered = vec![false; self.tokens.len()];
        for at in 0..self.tokens.len() {
            if self.text(at) == "@" {
                let end = self.annotation_end(at);
                covered[at..end].fill(true);
            }
        }
        covered
    }

    /// One past the name of an annotation, whose parts are two tokens apart.
    fn dotted_end(&self, at: usize) -> usize {
        let mut end = at + 2;
        while self.text(end) == "." && self.is_name(end + 1) {
            end += 2;
        }
        end.min(self.tokens.len())
    }

    pub fn is_name(&self, at: usize) -> bool {
        self.tokens.get(at).is_some_and(|token| token.kind == Kind::Identifier)
    }

    /// One past an annotation and its arguments.
    pub fn annotation_end(&self, at: usize) -> usize {
        let end = self.dotted_end(at);
        let close = if self.text(end) == "(" { self.close(end) } else { None };
        close.map_or(end, |close| close + 1)
    }

    pub fn after_annotations(&self, from: usize) -> usize {
        (from..self.tokens.len())
            .find(|at| !self.covered[*at])
            .unwrap_or(self.tokens.len())
    }

    /// Where the annotations start that run up to `at`.
    pub fn first_annotation(&self, at: usize) -> usize {
        (0..at)
            .rev()
            .find(|before| !self.covered[*before])
            .map_or(0, |before| before + 1)
    }
}

/// A brace that never closes holds nothing.
fn blocks(tokens: &[Token], close: &[Option<usize>]) -> Vec<Option<usize>> {
    let mut open: Vec<(usize, usize)> = Vec::new();
    tokens
        .iter()
        .enumerate()
        .map(|(at, token)| {
            while open.last().is_some_and(|(_, end)| *end <= at) {
                open.pop();
            }
            let block = open.last().map(|(start, _)| *start);
            if let ("{", Some(end)) = (token.text, close[at]) {
                open.push((at, end));
            }
            block
        })
        .collect()
}
