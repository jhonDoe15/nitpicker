//! picomatch's extglobs: `extglobOpen` and `extglobClose`.
use super::super::chars;
use super::risk::analyze;
use super::{ONE_CHAR, Parser, STAR, Token};

pub struct Extglob {
    pub kind: &'static str,
    close: String,
    pub conditions: usize,
    pub inner: String,
    pub parens: i32,
    output: String,
    start_index: isize,
    tokens_index: usize,
}

impl Parser {
    pub fn extglob_open(&mut self, kind: &'static str, value: char) {
        let (open, close) = match value {
            '!' => ("(?:(?!(?:", format!(")){STAR})")),
            '?' => ("(?:", ")?".to_string()),
            '+' => ("(?:", ")+".to_string()),
            '*' => ("(?:", ")*".to_string()),
            _ => ("(?:", ")".to_string()),
        };
        let extglob = Extglob {
            kind,
            close,
            conditions: 1,
            inner: String::new(),
            parens: self.parens,
            output: self.output.clone(),
            start_index: self.index,
            tokens_index: self.tokens.len(),
        };
        self.increment("parens");
        let first = if self.output.is_empty() { ONE_CHAR } else { "" };
        self.push(Token::new(kind, &value.to_string(), Some(first)));
        let paren = self.advance().map(String::from).unwrap_or_default();
        let mut token = Token::new("paren", &paren, Some(open));
        token.extglob = true;
        self.push(token);
        self.extglobs.push(extglob);
    }
}

/// `extglobClose`.
pub fn close_kind(parser: &mut Parser, extglob: Extglob) -> Option<()> {
    let start = extglob.start_index as usize;
    let end = parser.index as usize;
    let literal: String = parser.input[start..=end].iter().collect();
    let body: String = parser.input[start + 2..end.max(start + 2)].iter().collect();
    let analysis = analyze(&body)?;
    if (extglob.kind == "plus" || extglob.kind == "star") && analysis.risky {
        let safe = analysis
            .safe
            .map(|safe| format!("{}{safe}", if extglob.output.is_empty() { ONE_CHAR } else { "" }));
        let open = parser.tokens[extglob.tokens_index];
        let output = safe.unwrap_or_else(|| chars::escape_regex(&literal));
        let token = &mut parser.arena[open];
        token.kind = "text";
        token.value = literal;
        token.output = Some(output.clone());
        for index in extglob.tokens_index + 1..parser.tokens.len() {
            let id = parser.tokens[index];
            parser.arena[id].value.clear();
            parser.arena[id].output = Some(String::new());
        }
        parser.output = extglob.output.clone() + &output;
        parser.backtrack = true;
        let mut token = Token::new("paren", ")", Some(""));
        token.extglob = true;
        parser.push(token);
        parser.decrement("parens");
        return Some(());
    }
    let mut output = extglob.close.clone();
    if extglob.kind == "negate" {
        let mut extglob_star = parser.star.clone();
        if extglob.inner.chars().count() > 1 && extglob.inner.contains('/') {
            extglob_star = chars::globstar(parser.opts.dot);
        }
        let rest = parser.remaining();
        if extglob_star != parser.star || parser.eos() || (!rest.is_empty() && rest.chars().all(|c| c == ')')) {
            output = format!(")$)){extglob_star}");
        }
        if extglob.inner.contains('*') && is_plain_extension(&rest) {
            let options = super::super::Options {
                fastpaths: false,
                ..parser.opts
            };
            let (expression, _) = super::parse(&rest, options)?;
            output = format!("){expression}){extglob_star})");
        }
    }
    let mut token = Token::new("paren", ")", Some(&output));
    token.extglob = true;
    parser.push(token);
    parser.decrement("parens");
    Some(())
}

/// `/^\.[^\\/.]+$/`.
fn is_plain_extension(rest: &str) -> bool {
    rest.len() > 1 && rest.starts_with('.') && rest[1..].chars().all(|c| !matches!(c, '\\' | '/' | '.'))
}
