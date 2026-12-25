//! The part of the compiler's parser that reads a config file: an object literal, its members and values, with the
//! same recovery for missing commas, braces and values.
use super::scan::{self, Token};
use super::{Json, insert};

const RESERVED: &str = "break case catch class const continue debugger default delete do else enum export extends \
false finally for function if import in instanceof new null return super switch this throw true try typeof var void \
while with";
const STARTS: [&str; 10] = ["(", "!", "+", "~", "`", "/", "<", "++", "--", "#"];

#[derive(Clone, Copy, PartialEq)]
enum List {
    Members,
    Elements,
}

pub struct Parser {
    pub(super) tokens: Vec<Token>,
    pub(super) at: usize,
    lists: Vec<List>,
    pub broken: bool,
    pub skipped: bool,
}

impl Parser {
    pub fn new(text: &str) -> Parser {
        let (tokens, broken) = scan::tokens(text);
        let unread = |first: char| first.is_ascii_digit() || first == '\\';
        let skipped = tokens
            .iter()
            .any(|token| matches!(token, Token::Other(other) if other.starts_with(unread)));
        Parser {
            tokens,
            at: 0,
            lists: Vec::new(),
            broken,
            skipped,
        }
    }

    pub(super) fn token(&self) -> &Token {
        self.tokens.get(self.at).unwrap_or(&Token::End)
    }

    pub(super) fn ahead(&self, by: usize) -> &Token {
        self.tokens.get(self.at + by).unwrap_or(&Token::End)
    }

    pub(super) fn next(&mut self) {
        self.at = (self.at + 1).min(self.tokens.len());
    }

    pub(super) fn expect(&mut self, token: &Token) {
        if self.token() == token {
            self.next()
        } else {
            self.broken = true
        }
    }

    /// What the compiler makes of the whole file: its object, the first object of a root list, or else nothing.
    pub fn root(&mut self) -> Json {
        let mut found: Vec<(Json, bool)> = Vec::new();
        while *self.token() != Token::End {
            let expression = match self.token().clone() {
                Token::Open('[') => (self.list(), false),
                Token::Name(name) if matches!(name.as_str(), "true" | "false" | "null") => {
                    self.next();
                    (Json::Undefined, false)
                }
                Token::Minus if matches!(self.ahead(1), Token::Number(_)) && *self.ahead(2) != Token::Colon => {
                    self.at += 2;
                    (Json::Undefined, false)
                }
                Token::Number(_) | Token::Text(_) if *self.ahead(1) != Token::Colon => {
                    self.next();
                    (Json::Undefined, false)
                }
                _ => (self.object(), true),
            };
            if !found.is_empty() {
                self.broken = true;
            }
            found.push(expression);
        }
        match found.as_slice() {
            [(object, true)] => object.clone(),
            [(Json::List(items), false)] => items
                .iter()
                .find(|item| matches!(item, Json::Object(_)))
                .cloned()
                .unwrap_or(Json::Object(Vec::new())),
            [] | [_] => Json::Object(Vec::new()),
            many => many
                .iter()
                .find(|(_, object)| *object)
                .map(|(value, _)| value.clone())
                .unwrap_or(Json::Object(Vec::new())),
        }
    }

    fn is_member(token: &Token) -> bool {
        matches!(
            token,
            Token::Open('[') | Token::Text(_) | Token::Number(_) | Token::Name(_)
        ) || matches!(token, Token::Other(other) if matches!(other.as_str(), "*" | "..." | "." | "#"))
    }

    fn starts_value(token: &Token) -> bool {
        matches!(
            token,
            Token::Open(_) | Token::Text(_) | Token::Number(_) | Token::Name(_) | Token::Minus
        ) || matches!(token, Token::Other(other) if STARTS.contains(&other.as_str()) || other.starts_with('`'))
    }

    fn is_element(token: &Token) -> bool {
        matches!(token, Token::Comma)
            || Self::starts_value(token)
            || matches!(token, Token::Other(other) if other == "." || other == "...")
    }

    /// A token no list can use: the lists end when an enclosing one can, else the token is skipped.
    fn stray(&mut self) -> bool {
        self.broken = true;
        let token = self.token().clone();
        let wanted = self.lists.iter().any(|list| match list {
            List::Members => Self::is_member(&token) || token == Token::Close('}'),
            List::Elements => Self::is_element(&token) || token == Token::Close(']'),
        });
        if !wanted {
            self.next();
        }
        wanted
    }

    fn delimited(&mut self, kind: List, close: char, mut element: impl FnMut(&mut Self)) {
        self.lists.push(kind);
        loop {
            let token = self.token().clone();
            let accepted = if kind == List::Members {
                Self::is_member(&token)
            } else {
                Self::is_element(&token)
            };
            if accepted {
                let start = self.at;
                element(self);
                if *self.token() == Token::Comma {
                    self.next();
                    continue;
                }
                if matches!(self.token(), Token::End) || *self.token() == Token::Close(close) {
                    break;
                }
                self.broken = true;
                if start == self.at {
                    self.next();
                }
                continue;
            }
            if token == Token::End || token == Token::Close(close) || self.stray() {
                break;
            }
        }
        self.lists.pop();
        if *self.token() == Token::End {
            self.broken = true;
        } else {
            self.expect(&Token::Close(close));
        }
    }

    fn object(&mut self) -> Json {
        self.expect(&Token::Open('{'));
        let mut entries: Vec<(String, Json)> = Vec::new();
        self.delimited(List::Members, '}', |parser| {
            if let Some((key, value)) = parser.member() {
                insert(&mut entries, key, value);
            }
        });
        Json::Object(entries)
    }

    fn list(&mut self) -> Json {
        self.next();
        let mut items = Vec::new();
        self.delimited(List::Elements, ']', |parser| {
            if *parser.token() == Token::Comma {
                return;
            }
            items.push(parser.value());
        });
        Json::List(items.into_iter().filter(|item| *item != Json::Undefined).collect())
    }

    /// A property assignment as key and value; a computed key, spread, method or shorthand is none.
    fn member(&mut self) -> Option<(String, Json)> {
        let key = match self.token().clone() {
            Token::Text(text) | Token::Name(text) => {
                self.next();
                Some(text)
            }
            Token::Number(number) => {
                self.next();
                Some(number_text(number))
            }
            Token::Open('[') => self.computed(),
            Token::Other(other) if other == "..." => {
                self.next();
                self.skip();
                return None;
            }
            _ => {
                self.next();
                if matches!(self.token(), Token::Text(_) | Token::Name(_) | Token::Number(_)) {
                    self.next();
                } else if *self.token() == Token::Open('[') {
                    self.computed();
                }
                self.method();
                return None;
            }
        };
        let reserved = |name: &String| RESERVED.split(' ').any(|word| word == name);
        let identifier = matches!(&self.tokens[self.at.saturating_sub(1)], Token::Name(name) if !reserved(name));
        if matches!(self.token(), Token::Other(other) if other == "?" || other == "!") {
            self.skipped = true;
            self.next();
        }
        if matches!(self.token(), Token::Open('(')) || matches!(self.token(), Token::Other(other) if other == "<") {
            self.method();
            return None;
        }
        if identifier && *self.token() != Token::Colon {
            self.skipped = true;
            if matches!(self.token(), Token::Other(other) if other == "=") {
                self.next();
                self.skip();
            }
            return None;
        }
        self.expect(&Token::Colon);
        let value = self.value();
        key.map(|key| (key, value))
    }

    /// `[name]`: a string or number written alone in it names the property, as the compiler reads it.
    fn computed(&mut self) -> Option<String> {
        self.skipped = true;
        self.next();
        let literal = match self.token().clone() {
            Token::Text(text) => Some(text),
            Token::Number(number) => Some(number_text(number)),
            _ => None,
        };
        self.skip();
        let mut alone = self.at;
        while *self.token() == Token::Comma {
            self.next();
            self.skip();
            alone = usize::MAX;
        }
        let literal = literal.filter(|_| {
            alone == self.at
                && self
                    .tokens
                    .get(self.at - 1)
                    .is_some_and(|last| matches!(last, Token::Text(_) | Token::Number(_)))
        });
        self.expect(&Token::Close(']'));
        literal
    }

    pub(super) fn value(&mut self) -> Json {
        let value = match self.token().clone() {
            Token::Open('{') => self.object(),
            Token::Open('[') => self.list(),
            Token::Text(text) => {
                self.next();
                Json::Text(text)
            }
            Token::Number(number) => {
                self.next();
                Json::Number(number)
            }
            Token::Minus if matches!(self.ahead(1), Token::Number(_)) => {
                let Token::Number(number) = self.ahead(1).clone() else {
                    unreachable!()
                };
                self.at += 2;
                Json::Number(-number)
            }
            Token::Name(name) if matches!(name.as_str(), "true" | "false" | "null") => {
                self.next();
                match name.as_str() {
                    "true" => Json::Bool(true),
                    "false" => Json::Bool(false),
                    _ => Json::Null,
                }
            }
            token if Self::starts_value(&token) => {
                self.skip();
                return Json::Undefined;
            }
            _ => {
                self.broken = true;
                return Json::Undefined;
            }
        };
        if self.continues() {
            self.skip_rest();
            return Json::Undefined;
        }
        value
    }
}

fn number_text(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e21 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}
