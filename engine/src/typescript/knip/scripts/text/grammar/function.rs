//! Function definitions, read as unbash reads them: `name ( ) body` and `function name [( )] body`, the body being
//! one command (usually a `{ …; }` group). knip walks the body where the definition stands.
use super::super::shell::{RESERVED, Token, is_name};
use super::Parser;

impl Parser<'_> {
    /// Whether the cursor is at `name ( )`, the name being neither a reserved word nor an assignment.
    pub(super) fn function_parens(&self) -> bool {
        let named = match self.tokens.get(self.at) {
            Some(Token::Word(word)) => {
                let assignment = word.text.find(['=', '+']).is_some_and(|at| is_name(&word.text[..at]));
                !RESERVED.contains(&word.text.as_str()) && !assignment
            }
            _ => false,
        };
        named && self.operator_at(1) == Some("(") && self.operator_at(2) == Some(")")
    }

    fn operator_at(&self, offset: usize) -> Option<&'static str> {
        match self.tokens.get(self.at + offset) {
            Some(Token::Operator(operator)) => Some(operator),
            _ => None,
        }
    }

    /// The definition at the cursor; a body that is no command is refused.
    pub(super) fn function(&mut self) -> Option<()> {
        let start = self.at;
        if self.peek_word() == Some("function") {
            self.at += 1;
        }
        let Some(Token::Word(name)) = self.tokens.get(self.at) else { return None };
        let name = name.text.clone();
        self.at += 1;
        let parameters = self.peek_operator() == Some("(") && self.operator_at(1) == Some(")");
        if parameters {
            self.at += 2;
        }
        if parameters || self.peek_operator() != Some("(") {
            self.skip_newlines();
        }
        self.command()?;
        self.defined = Some((start, self.at, name));
        Some(())
    }
}
