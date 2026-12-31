//! Which names stand around a literal of a test: in its method, or outside of all methods.
use super::{NAME_WINDOW, STATEMENT_WINDOW, depth_step};
use crate::java::tokens::{Kind, Token};
use rustc_hash::FxHashMap;
use std::ops::RangeInclusive;

/// The part of a file whose names count as near a literal.
#[derive(Clone, Debug)]
pub enum Scope {
    Method(RangeInclusive<usize>),
    /// Everything but the methods.
    Outside,
}

pub struct Names<'a> {
    /// Where each identifier stands, first to last.
    positions: FxHashMap<&'a str, Vec<usize>>,
    /// The bodies of the methods, in order.
    bodies: Vec<RangeInclusive<usize>>,
}

fn declares_type(text: &str) -> bool {
    matches!(text, "class" | "interface" | "enum" | "record" | "object" | "new")
}

/// Whether the parenthesis that closes at `close` belongs to a type or a creation rather than a method.
fn closes_type(tokens: &[Token], close: usize) -> bool {
    let mut depth = 0;
    for token in tokens[close.saturating_sub(STATEMENT_WINDOW)..=close].iter().rev() {
        depth += depth_step(token.text);
        if depth == 0 && matches!(token.text, ";" | "{" | "}") {
            return false;
        }
        if depth == 0 && declares_type(token.text) {
            return true;
        }
    }
    false
}

fn is_header_token(token: &Token) -> bool {
    matches!(token.text, "." | "," | "<" | ">" | "?" | "[" | "]")
        || (token.kind == Kind::Identifier && !declares_type(token.text))
}

/// Whether a `{` opens a method: only a return type or a `throws` clause stands between it and a parenthesis.
fn opens_body(tokens: &[Token], open: usize) -> bool {
    let from = open.saturating_sub(NAME_WINDOW);
    let stop = (from..open).rfind(|at| tokens[*at].text == ")" || !is_header_token(&tokens[*at]));
    stop.is_some_and(|at| tokens[at].text == ")" && !closes_type(tokens, at))
}

fn closing_brace(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0;
    for (at, token) in tokens.iter().enumerate().skip(open) {
        depth += match token.text {
            "{" => 1,
            "}" => -1,
            _ => 0,
        };
        if depth == 0 {
            return at;
        }
    }
    tokens.len() - 1
}

fn method_bodies(tokens: &[Token]) -> Vec<RangeInclusive<usize>> {
    let mut bodies = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        if tokens[index].text == "{" && opens_body(tokens, index) {
            let end = closing_brace(tokens, index);
            bodies.push(index..=end);
            index = end;
        }
        index += 1;
    }
    bodies
}

impl<'a> Names<'a> {
    pub fn of(tokens: &[Token<'a>]) -> Names<'a> {
        let mut positions: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
        for (index, token) in tokens.iter().enumerate() {
            if token.kind == Kind::Identifier {
                positions.entry(token.text).or_default().push(index);
            }
        }
        Names {
            positions,
            bodies: method_bodies(tokens),
        }
    }

    /// Whether a name stands at one of the positions from `from` up to `to`.
    pub fn between(&self, name: &str, from: usize, to: usize) -> bool {
        self.positions.get(name).is_some_and(|positions| {
            let first = positions.partition_point(|position| *position < from);
            positions.get(first).is_some_and(|position| *position < to)
        })
    }

    fn body_at(&self, index: usize) -> Option<&RangeInclusive<usize>> {
        let after = self.bodies.partition_point(|body| *body.start() <= index);
        let body = self.bodies.get(after.checked_sub(1)?)?;
        body.contains(&index).then_some(body)
    }

    pub fn scope_at(&self, index: usize) -> Scope {
        self.body_at(index)
            .map_or(Scope::Outside, |body| Scope::Method(body.clone()))
    }

    pub fn in_scope(&self, name: &str, scope: &Scope) -> bool {
        match scope {
            Scope::Method(body) => self.between(name, *body.start(), *body.end() + 1),
            Scope::Outside => self
                .positions
                .get(name)
                .is_some_and(|positions| positions.iter().any(|position| self.body_at(*position).is_none())),
        }
    }
}
