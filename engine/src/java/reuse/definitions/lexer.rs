//! The tokens of a Java file as the reuse definitions write them.
use crate::java::tokens;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Token {
    pub text: String,
    pub kind: &'static str,
    pub line: usize,
}

impl From<&tokens::Token<'_>> for Token {
    fn from(token: &tokens::Token) -> Token {
        Token {
            text: token.text.to_string(),
            kind: token.kind.name(),
            line: token.line as usize,
        }
    }
}
