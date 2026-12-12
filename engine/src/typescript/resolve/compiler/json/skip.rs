//! Skipping what the compiler parses as an expression but does not convert: methods, groups, operands and the
//! operators that continue an expression.
use super::parser::Parser;
use super::scan::Token;

const CONTINUES: [&str; 14] = ["+", "*", "/", "%", "=", "<", ">", "&", "|", "^", "?", ".", "!", "`"];

impl Parser {
    pub(super) fn method(&mut self) {
        self.skipped = true;
        if matches!(self.token(), Token::Other(other) if other == "<") {
            while !matches!(self.token(), Token::End | Token::Open('(')) {
                self.next();
            }
        }
        self.group();
        if *self.token() == Token::Colon {
            self.next();
            self.skip();
        }
        if *self.token() == Token::Open('{') {
            self.group();
        }
    }

    pub(super) fn continues(&self) -> bool {
        match self.token() {
            Token::Minus | Token::Open('[') | Token::Open('(') => true,
            Token::Other(other) => CONTINUES.iter().any(|start| other.starts_with(start)),
            Token::Name(name) => matches!(name.as_str(), "in" | "instanceof" | "as" | "satisfies"),
            _ => false,
        }
    }

    /// Skips a bracketed group with what it holds.
    pub(super) fn group(&mut self) {
        if !matches!(self.token(), Token::Open(_)) {
            return;
        }
        let mut depth = 0usize;
        loop {
            match self.token() {
                Token::End => return,
                Token::Open(_) => depth += 1,
                Token::Close(_) => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        self.next();
                        return;
                    }
                }
                _ => {}
            }
            self.next();
        }
    }

    /// Skips one operand: prefix operators, then a name, literal or group.
    pub(super) fn operand(&mut self) -> bool {
        while matches!(self.token(), Token::Minus)
            || matches!(self.token(), Token::Other(other) if matches!(other.as_str(), "!" | "~" | "+" | "++" | "--"))
        {
            self.next();
        }
        match self.token() {
            Token::Open(_) => self.group(),
            Token::Text(_) | Token::Number(_) | Token::Name(_) | Token::Other(_) => self.next(),
            _ => return false,
        }
        true
    }

    /// Skips what continues an expression after an operand: member access, calls, and binary operators with their
    /// right operand, the way the compiler's expression parser would take them.
    pub(super) fn skip_rest(&mut self) {
        self.skipped = true;
        let mut questions = 0usize;
        loop {
            match self.token().clone() {
                Token::Open('(') | Token::Open('[') => self.group(),
                Token::Other(other) if other == "." || other == "?." => {
                    self.next();
                    self.next();
                }
                Token::Colon if questions > 0 => {
                    questions -= 1;
                    self.next();
                    if !self.operand() {
                        return;
                    }
                }
                _ if self.continues() => {
                    if matches!(self.token(), Token::Other(other) if other == "?") {
                        questions += 1;
                    }
                    self.next();
                    if !self.operand() {
                        return;
                    }
                }
                _ => return,
            }
        }
    }

    /// Skips an expression whose value the compiler would not convert.
    pub(super) fn skip(&mut self) {
        self.skipped = true;
        if self.operand() {
            self.skip_rest();
        }
    }
}
