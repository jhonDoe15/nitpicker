//! Values: literals, variables, calls, functions, maps and arrays.
use super::lexer::Tok;
use super::syntax::{Expr, Key, Lambda};
use super::{Parsed, Parser, boxed};
use crate::java::pmd::xpath::value::Own;
use std::sync::Arc;

fn own(text: &str) -> Own<str> {
    Own(Arc::from(text))
}

impl Parser {
    pub fn primary(&mut self) -> Parsed {
        let token = self.peek().clone();
        if token == Tok::Sym("$") {
            return Ok(Expr::Variable(self.variable()?));
        }
        let start = self.at;
        self.at += 1;
        match token {
            Tok::Int(whole) => Ok(Expr::Whole(whole)),
            Tok::Real(real) => Ok(Expr::Real(real)),
            Tok::Text(text) => Ok(Expr::Text(own(&text))),
            Tok::Sym("(") => self.rest_until(")"),
            Tok::Sym(".") => Ok(Expr::Context),
            Tok::Sym("?") => Ok(Expr::OwnLookup(self.key()?)),
            Tok::Sym("[") => Ok(Expr::Array(self.listed("]", Parser::single)?)),
            Tok::Name(name) => self.named(&name),
            other => Err(format!("unexpected {other:?} at token {start}")),
        }
    }

    /// The expression up to a closing symbol, the empty sequence when there is none.
    fn rest_until(&mut self, end: &str) -> Parsed {
        if self.take(end) {
            return Ok(Expr::Sequence(Vec::new()));
        }
        let inner = self.expr()?;
        self.expect(end)?;
        Ok(inner)
    }

    /// Parts with commas between them up to a closing symbol, possibly none.
    fn listed<T>(&mut self, end: &str, part: fn(&mut Parser) -> Result<T, String>) -> Result<Vec<T>, String> {
        let all = if self.sym(end) {
            Vec::new()
        } else {
            self.separated(part)?
        };
        self.expect(end)?;
        Ok(all)
    }

    pub fn arguments(&mut self) -> Result<Vec<Expr>, String> {
        self.expect("(")?;
        self.listed(")", Parser::single)
    }

    pub fn key(&mut self) -> Result<Key, String> {
        let token = self.peek().clone();
        self.at += 1;
        match token {
            Tok::Name(name) => Ok(Key::Name(own(&name))),
            Tok::Int(whole) => Ok(Key::Whole(whole)),
            Tok::Sym("*") => Ok(Key::All),
            Tok::Sym("(") => Ok(Key::Computed(boxed(self.rest_until(")")?))),
            other => Err(format!("bad lookup key {other:?}")),
        }
    }

    /// What starts with a name that is no test of a node: a function, a map, an array or a call.
    fn named(&mut self, name: &str) -> Parsed {
        if name == "function" && self.take("(") {
            return self.inline();
        }
        if name == "map" && self.take("{") {
            return Ok(Expr::Map(self.listed("}", Parser::entry)?));
        }
        if name == "array" && self.take("{") {
            return Ok(Expr::Call(own("array:of"), vec![self.rest_until("}")?]));
        }
        let function = own(name.trim_start_matches("fn:"));
        if self.take("#") {
            let Tok::Int(arity) = *self.peek() else {
                return Err("expected an arity".to_string());
            };
            self.at += 1;
            return Ok(Expr::Reference(function, arity as usize));
        }
        Ok(Expr::Call(function, self.arguments()?))
    }

    fn entry(&mut self) -> Result<(Expr, Expr), String> {
        let key = self.single()?;
        self.expect(":")?;
        Ok((key, self.single()?))
    }

    fn inline(&mut self) -> Parsed {
        let parameters = self.listed(")", |parser| {
            let name = parser.variable()?;
            parser.skip_declared_type()?;
            Ok(name)
        })?;
        self.skip_declared_type()?;
        self.expect("{")?;
        let body = self.rest_until("}")?;
        Ok(Expr::Inline(Own(Arc::new(Lambda { parameters, body }))))
    }

    /// Reads over a declared type, if there is one; types are not checked.
    fn skip_declared_type(&mut self) -> Result<(), String> {
        if !self.take_word("as") {
            return Ok(());
        }
        self.name()?;
        if self.take("(") {
            let mut depth = 1;
            while depth > 0 {
                match self.peek() {
                    Tok::Sym("(") => depth += 1,
                    Tok::Sym(")") => depth -= 1,
                    Tok::End => return Err("type without end".to_string()),
                    _ => {}
                }
                self.at += 1;
            }
        }
        if self.sym("?") || self.sym("*") || self.sym("+") {
            self.at += 1;
        }
        Ok(())
    }
}
