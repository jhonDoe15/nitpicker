//! Statements, blocks and assignments inside a method.
use super::{At, Source, Span};

/// `name = value` inside a method, declared there or not.
#[derive(Clone, Copy)]
pub struct Assignment<'a> {
    pub name: &'a str,
    pub at: At,
    /// One past the value.
    pub end: At,
}

impl Assignment<'_> {
    pub fn value(&self) -> Span {
        Span::new(self.at + 2, self.end)
    }

    /// Whether a token stands in the value.
    pub fn holds(&self, index: At) -> bool {
        self.at < index && index < self.end
    }
}

pub struct Branch {
    pub span: Span,
    /// The token after the branch.
    pub next: At,
}

impl<'a> Source<'a> {
    /// Where the statement that `from` lies in stops, and whether a `;` or a Kotlin line break ends it there.
    pub fn statement_stop(&self, from: At) -> (At, bool) {
        for step in self.forward(from) {
            let index = step.index;
            let text = self.text(index);
            let ends = if self.kotlin {
                index > from && self.starts_line(index)
            } else {
                text == ";"
            };
            if ends || text == "}" {
                return (index, ends);
            }
        }
        (self.len(), false)
    }

    /// The inside of the block that opens at `start`.
    pub fn block_branch(&self, start: At) -> Option<Branch> {
        let close = self.partner(start);
        (self.text(start) == "{" && close > start).then(|| Branch {
            span: Span::new(start + 1, close),
            next: close + 1,
        })
    }

    pub fn assignments(&self, span: Span) -> impl Iterator<Item = Assignment<'a>> + '_ {
        (span.from + 1..span.to)
            .filter(|index| self.is_name(*index) && self.text(index + 1) == "=" && self.text(index - 1) != ".")
            .map(|at| Assignment {
                name: self.text(at),
                at,
                end: self.statement_stop(at + 2).0,
            })
    }

    /// Where a variable is read in a span: not as a member, nor where it is assigned.
    pub fn uses<'s>(&'s self, span: Span, name: &'s str) -> impl Iterator<Item = At> + 's {
        (span.from..span.to).filter(move |index| {
            self.text(*index) == name && self.text(index - 1) != "." && self.text(index + 1) != "="
        })
    }

    /// The function that a token is an argument of, directly.
    pub fn callee(&self, index: At) -> Option<&'a str> {
        let open = self.opener(index);
        (self.text(open) == "(" && open > 0).then(|| self.text(open - 1))
    }

    /// Whether the parenthesis at `paren` holds the arguments of a `new`.
    pub fn is_creation(&self, paren: At) -> bool {
        let mut at = paren - 1;
        while (self.is_name(at) && self.text(at) != "new") || matches!(self.text(at), "." | "<" | ">" | "," | "?") {
            at -= 1;
        }
        self.text(at) == "new" && at < paren - 1
    }
}

pub fn is_relation(text: &str) -> bool {
    matches!(text, "<" | ">" | "<=" | ">=")
}
