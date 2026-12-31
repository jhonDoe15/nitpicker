//! Parser for the XPath 3.1 expressions of PMD rules.
mod lexer;
mod operators;
mod primary;
mod shape;
mod steps;
mod syntax;

pub use shape::{gives_a_flag, unfocused};
pub use syntax::{Axis, Cmp, Expr, Key, Lambda, Math, Order, Sets, Test};

use super::value::{Item, Literals, Own, Seq};
use lexer::{Tok, lex};
use shape::{Reads, several};
use std::collections::HashSet;
use std::sync::Arc;

pub struct Parser {
    tokens: Vec<Tok>,
    at: usize,
    pub names: Vec<String>,
    /// Variables that hold at most one item wherever they are declared.
    singles: HashSet<u32>,
}

type Parsed = Result<Expr, String>;

fn boxed(expr: Expr) -> Box<Expr> {
    Box::new(expr)
}

impl Parser {
    pub fn parse(source: &str, names: Vec<String>) -> Result<(Expr, Vec<String>), String> {
        let mut parser = Parser {
            tokens: lex(source)?,
            at: 0,
            names,
            singles: HashSet::new(),
        };
        let expr = parser.expr()?;
        if parser.peek() != &Tok::End {
            return Err(format!("unexpected {:?} at token {}", parser.peek(), parser.at));
        }
        super::attributes::check(&expr)?;
        Ok((expr, parser.names))
    }

    fn peek(&self) -> &Tok {
        &self.tokens[self.at]
    }

    fn ahead(&self, by: usize) -> &Tok {
        self.tokens.get(self.at + by).unwrap_or(&Tok::End)
    }

    fn sym(&self, symbol: &str) -> bool {
        matches!(self.peek(), Tok::Sym(found) if *found == symbol)
    }

    fn word(&self, word: &str) -> bool {
        matches!(self.peek(), Tok::Name(found) if found == word)
    }

    fn take(&mut self, symbol: &str) -> bool {
        let found = self.sym(symbol);
        self.at += usize::from(found);
        found
    }

    fn take_word(&mut self, word: &str) -> bool {
        let found = self.word(word);
        self.at += usize::from(found);
        found
    }

    fn expect(&mut self, symbol: &str) -> Result<(), String> {
        if self.take(symbol) {
            Ok(())
        } else {
            Err(format!(
                "expected {symbol}, found {:?} at token {}",
                self.peek(),
                self.at
            ))
        }
    }

    fn expect_word(&mut self, word: &str) -> Result<(), String> {
        if self.take_word(word) {
            Ok(())
        } else {
            Err(format!("expected {word}, found {:?} at token {}", self.peek(), self.at))
        }
    }

    fn name(&mut self) -> Result<String, String> {
        match self.peek().clone() {
            Tok::Name(name) => {
                self.at += 1;
                Ok(name)
            }
            other => Err(format!("expected a name, found {other:?} at token {}", self.at)),
        }
    }

    fn variable(&mut self) -> Result<u32, String> {
        self.expect("$")?;
        let name = self.name()?;
        Ok(self.intern(&name))
    }

    pub fn intern(&mut self, name: &str) -> u32 {
        if let Some(found) = self.names.iter().position(|known| known == name) {
            return found as u32;
        }
        self.names.push(name.to_string());
        self.names.len() as u32 - 1
    }

    fn expr(&mut self) -> Parsed {
        let first = self.single()?;
        if !self.take(",") {
            return Ok(first);
        }
        let mut all = vec![first];
        all.extend(self.separated(Parser::single)?);
        let literal = |part: &Expr| match part {
            Expr::Text(text) => Some(Item::Text(text.0.clone())),
            Expr::Whole(whole) => Some(Item::Whole(*whole)),
            _ => None,
        };
        match all.iter().map(literal).collect::<Option<Vec<_>>>() {
            Some(items) => Ok(Expr::Fixed(Literals(Seq::from(items)))),
            None => Ok(Expr::Sequence(all)),
        }
    }

    /// Parts with commas between them, at least one.
    fn separated<T>(&mut self, part: fn(&mut Parser) -> Result<T, String>) -> Result<Vec<T>, String> {
        let mut all = vec![part(self)?];
        while self.take(",") {
            all.push(part(self)?);
        }
        Ok(all)
    }

    fn single(&mut self) -> Parsed {
        match (self.peek(), self.ahead(1)) {
            (Tok::Name(word), Tok::Sym("$")) => match word.as_str() {
                "for" => self.for_each(),
                "let" => self.let_in(),
                "some" => self.quantified(false),
                "every" => self.quantified(true),
                _ => self.or(),
            },
            (Tok::Name(word), Tok::Sym("(")) if word == "if" => self.condition(),
            _ => self.or(),
        }
    }

    /// `$name in range`, one or more.
    fn ranges(&mut self) -> Result<Vec<(u32, Expr)>, String> {
        self.at += 1;
        self.separated(|parser| {
            let name = parser.variable()?;
            parser.expect_word("in")?;
            parser.singles.insert(name);
            Ok((name, parser.single()?))
        })
    }

    fn for_each(&mut self) -> Parsed {
        let ranges = self.ranges()?;
        self.expect_word("return")?;
        let body = self.single()?;
        let around = |body, (name, range)| Expr::For(name, boxed(range), boxed(body));
        Ok(ranges.into_iter().rev().fold(body, around))
    }

    fn quantified(&mut self, every: bool) -> Parsed {
        let ranges = self.ranges()?;
        self.expect_word("satisfies")?;
        let body = self.single()?;
        let around = |body, (name, range)| Expr::Quantified(every, name, boxed(range), boxed(body));
        Ok(ranges.into_iter().rev().fold(body, around))
    }

    fn let_in(&mut self) -> Parsed {
        self.at += 1;
        let bindings = self.separated(|parser| {
            let name = parser.variable()?;
            parser.expect(":=")?;
            let value = parser.single()?;
            let several = several(&value, &parser.singles);
            if !several {
                parser.singles.insert(name);
            }
            let later = several && unfocused(&value);
            Ok((name, value, later))
        })?;
        self.expect_word("return")?;
        let mut body = self.single()?;
        for (name, value, later) in bindings.into_iter().rev() {
            // A variable read at most once, and not from inside a loop, is worked out where it is read.
            let reads = Reads::of(&body, name);
            let later = later || (reads.count <= 1 && !reads.is_looped);
            body = Expr::Let(name, Own(Arc::new(value)), boxed(body), later);
        }
        Ok(body)
    }

    fn condition(&mut self) -> Parsed {
        self.at += 2;
        let condition = self.expr()?;
        self.expect(")")?;
        self.expect_word("then")?;
        let then = self.single()?;
        self.expect_word("else")?;
        let otherwise = self.single()?;
        Ok(Expr::If(boxed(condition), boxed(then), boxed(otherwise)))
    }
}
