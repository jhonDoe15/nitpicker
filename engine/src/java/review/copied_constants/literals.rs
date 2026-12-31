//! The literals of a test file that could be copies of a constant, and the statement each stands in.
use super::values::{Literal, token_value};
use super::{NAME_WINDOW, STATEMENT_WINDOW, depth_step};
use crate::java::tokens::{Kind, Token};
use std::ops::Range;

const ANNOTATION_WINDOW: usize = 4000;
const TEST_NAME_CALLS: [&str; 18] = [
    "test",
    "it",
    "xit",
    "fit",
    "xtest",
    "describe",
    "xdescribe",
    "fdescribe",
    "context",
    "xcontext",
    "should",
    "xshould",
    "given",
    "and",
    "feature",
    "scenario",
    "dynamicTest",
    "dynamicContainer",
];

pub struct TestFile<'t, 'a> {
    pub kotlin: bool,
    pub tokens: &'t [Token<'a>],
}

impl<'a> TestFile<'_, 'a> {
    fn text(&self, index: usize) -> &'a str {
        self.tokens.get(index).map_or("", |token| token.text)
    }

    fn before(&self, index: usize, distance: usize) -> Option<&Token<'a>> {
        self.tokens.get(index.checked_sub(distance)?)
    }

    fn closing_paren(&self, open: usize) -> usize {
        let end = self.tokens.len().min(open + ANNOTATION_WINDOW);
        let mut depth = 0;
        for at in open..end {
            depth += depth_step(self.text(at));
            if depth == 0 {
                return at;
            }
        }
        end - 1
    }

    /// The last token of the annotation at `at`, or `at` itself where it has no arguments.
    fn annotation_end(&self, at: usize) -> usize {
        let end = self.tokens.len().min(at + 1 + NAME_WINDOW);
        let after = (at + 1..end).find(|index| {
            let token = &self.tokens[*index];
            token.kind != Kind::Identifier && token.text != "." && token.text != ":"
        });
        match after {
            Some(open) if self.text(open) == "(" => self.closing_paren(open),
            _ => at,
        }
    }

    fn opens_spec_body(&self, index: usize) -> bool {
        let after = self.tokens.get(index + 1);
        let named = after.is_some_and(|token| token.text == "-" || token.kind == Kind::Identifier);
        self.text(index + 1) == "{" || (named && self.text(index + 2) == "{")
    }

    /// Whether a string names a test: the first argument of a call such as `test`, or in Kotlin what a body follows.
    fn is_test_name(&self, index: usize) -> bool {
        let first_argument = self.before(index, 1).is_some_and(|token| token.text == "(")
            && self
                .before(index, 2)
                .is_some_and(|token| TEST_NAME_CALLS.contains(&token.text));
        first_argument || (self.kotlin && self.opens_spec_body(index))
    }

    fn is_negated(&self, index: usize) -> bool {
        let subtracts = self
            .before(index, 2)
            .is_some_and(|token| token.kind != Kind::Operator || matches!(token.text, ")" | "]"));
        self.before(index, 1).is_some_and(|token| token.text == "-") && !subtracts
    }

    fn literal_at(&self, index: usize) -> Option<Literal<'a>> {
        let token = &self.tokens[index];
        let negated = match token.kind {
            Kind::String => false,
            Kind::Number => self.is_negated(index),
            _ => return None,
        };
        token_value(token.text, negated, self.kotlin).filter(|value| !value.is_trivial())
    }

    /// The literals after the header, without those of annotations and the names of tests.
    pub fn literals(&self, header_end: usize) -> Vec<(usize, Literal<'a>)> {
        let mut found = Vec::new();
        let mut annotated = 0;
        for index in 0..self.tokens.len() {
            let accessed = self
                .before(index, 1)
                .is_some_and(|token| token.kind == Kind::Identifier);
            if self.text(index) == "@" && !accessed {
                annotated = annotated.max(self.annotation_end(index) + 1);
            }
            if index < header_end || index < annotated {
                continue;
            }
            if let Some(value) = self.literal_at(index)
                && !self.is_test_name(index)
            {
                found.push((index, value));
            }
        }
        found
    }

    /// Whether a Kotlin statement ends with the line of a token.
    fn ends_line(&self, index: usize) -> bool {
        let (Some(token), Some(next)) = (self.tokens.get(index), self.tokens.get(index + 1)) else {
            return false;
        };
        self.kotlin && token.line < next.line && !continues_after(token.text) && !continues_before(next.text)
    }

    /// The statement around a token, at most a window to each side.
    pub fn statement(&self, index: usize) -> Range<usize> {
        self.statement_start(index)..self.statement_end(index)
    }

    fn statement_start(&self, index: usize) -> usize {
        let from = index.saturating_sub(STATEMENT_WINDOW);
        let mut depth = 0;
        for at in (from..index).rev() {
            let text = self.text(at);
            if depth == 0 && (ends_statement(text) || self.ends_line(at)) {
                return at + 1;
            }
            depth = 0.max(depth - depth_step(text));
        }
        from
    }

    fn statement_end(&self, index: usize) -> usize {
        let to = self.tokens.len().min(index + STATEMENT_WINDOW);
        let mut depth = 0;
        for at in index + 1..to {
            let text = self.text(at);
            if depth == 0 && (ends_statement(text) || self.ends_line(at - 1)) {
                return at;
            }
            depth = 0.max(depth + depth_step(text));
        }
        to
    }
}

fn ends_statement(text: &str) -> bool {
    matches!(text, ";" | "{" | "}")
}

fn continues_after(text: &str) -> bool {
    matches!(
        text,
        "(" | "["
            | ","
            | "="
            | "."
            | "?."
            | "::"
            | "->"
            | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | "&&"
            | "||"
            | "?:"
            | "=="
            | "!="
            | "<"
            | ">"
            | "<="
            | ">="
    )
}

fn continues_before(text: &str) -> bool {
    matches!(text, "." | "?." | "?:" | "&&" | "||" | ")" | "]")
}
