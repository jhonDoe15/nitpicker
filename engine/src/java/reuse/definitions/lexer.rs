//! The tokens of a Java file as the reuse definitions keep and write them.
use crate::java::tokens;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Token {
    pub text: String,
    pub kind: &'static str,
    pub line: usize,
}

/// The tokens of Java source text, comments left out, each with its 1-based line.
pub fn tokenize(source: &str) -> Vec<Token> {
    tokens::tokenize(source, false)
        .into_iter()
        .map(|token| Token {
            text: token.text.to_string(),
            kind: token.kind.name(),
            line: token.line as usize,
        })
        .collect()
}
