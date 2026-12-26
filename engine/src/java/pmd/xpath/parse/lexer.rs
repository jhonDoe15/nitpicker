//! Cuts the text of an expression into tokens.
#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Int(i64),
    Real(f64),
    Text(String),
    Name(String),
    Sym(&'static str),
    End,
}

const SYMBOLS: &[&str] = &[
    "//", "||", "!=", "<=", ">=", "<<", ">>", "::", ":=", "=>", "..", "(", ")", "[", "]", "{", "}", ",", "/", "|", "!",
    "=", "<", ">", "+", "-", "*", "@", ".", "$", "?", "#", ":",
];

pub fn lex(source: &str) -> Result<Vec<Tok>, String> {
    let mut lexer = Lexer {
        chars: source.chars().collect(),
        at: 0,
    };
    let mut tokens = Vec::new();
    while let Some(c) = lexer.ahead(0) {
        if c.is_whitespace() {
            lexer.at += 1;
        } else if lexer.is_at(['(', ':']) {
            lexer.skip_comment();
        } else {
            tokens.push(lexer.token(c)?);
        }
    }
    tokens.push(Tok::End);
    Ok(tokens)
}

fn starts_name(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn in_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.')
}

struct Lexer {
    chars: Vec<char>,
    at: usize,
}

impl Lexer {
    fn ahead(&self, by: usize) -> Option<char> {
        self.chars.get(self.at + by).copied()
    }

    fn is_at(&self, pair: [char; 2]) -> bool {
        self.chars[self.at..].starts_with(&pair)
    }

    fn skip(&mut self, wanted: fn(char) -> bool) {
        while self.ahead(0).is_some_and(wanted) {
            self.at += 1;
        }
    }

    fn written_from(&self, start: usize) -> String {
        self.chars[start..self.at].iter().collect()
    }

    /// Comments may hold comments.
    fn skip_comment(&mut self) {
        let mut depth = 1;
        self.at += 2;
        while self.at < self.chars.len() && depth > 0 {
            if self.is_at(['(', ':']) {
                depth += 1;
                self.at += 2;
            } else if self.is_at([':', ')']) {
                depth -= 1;
                self.at += 2;
            } else {
                self.at += 1;
            }
        }
    }

    fn token(&mut self, first: char) -> Result<Tok, String> {
        let digit_follows = |lexer: &Lexer| lexer.ahead(1).is_some_and(|next| next.is_ascii_digit());
        if first.is_ascii_digit() || (first == '.' && digit_follows(self)) {
            return self.number();
        }
        if matches!(first, '"' | '\'') {
            return self.text(first);
        }
        if starts_name(first) || (self.is_at(['*', ':']) && self.ahead(2).is_some_and(starts_name)) {
            return Ok(self.name());
        }
        let rest = &self.chars[self.at..(self.at + 2).min(self.chars.len())];
        let rest: String = rest.iter().collect();
        let symbol = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol));
        let symbol = symbol.ok_or_else(|| format!("unexpected character {first}"))?;
        self.at += symbol.len();
        Ok(Tok::Sym(symbol))
    }

    fn number(&mut self) -> Result<Tok, String> {
        let start = self.at;
        let mut is_real = false;
        self.skip(|c| c.is_ascii_digit());
        if self.ahead(0) == Some('.') && self.ahead(1) != Some('.') {
            is_real = true;
            self.at += 1;
            self.skip(|c| c.is_ascii_digit());
        }
        let sign = usize::from(matches!(self.ahead(1), Some('+' | '-')));
        let has_power = matches!(self.ahead(0), Some('e' | 'E'));
        if has_power && self.ahead(1 + sign).is_some_and(|digit| digit.is_ascii_digit()) {
            is_real = true;
            self.at += 1 + sign;
            self.skip(|c| c.is_ascii_digit());
        }
        let written = self.written_from(start);
        let read = if is_real {
            written.parse().ok().map(Tok::Real)
        } else {
            written.parse().ok().map(Tok::Int)
        };
        read.ok_or_else(|| format!("number {written}"))
    }

    /// A string; a quote inside it is written twice.
    fn text(&mut self, quote: char) -> Result<Tok, String> {
        let mut value = String::new();
        self.at += 1;
        loop {
            let next = self.ahead(0).ok_or("string without end")?;
            self.at += 1;
            if next == quote {
                if self.ahead(0) != Some(quote) {
                    return Ok(Tok::Text(value));
                }
                self.at += 1;
            }
            value.push(next);
        }
    }

    /// A name, with its prefix if it has one; either part may be a `*`.
    fn name(&mut self) -> Tok {
        let start = self.at;
        if self.ahead(0) == Some('*') {
            self.at += 2;
            self.name_part();
            return Tok::Name(self.written_from(start));
        }
        self.name_part();
        let has_prefix = self.ahead(0) == Some(':');
        match self.ahead(1).filter(|_| has_prefix) {
            Some('*') => self.at += 2,
            Some(next) if starts_name(next) => {
                self.at += 1;
                self.name_part();
            }
            _ => {}
        }
        Tok::Name(self.written_from(start))
    }

    /// Moves past a name; a dash or a dot at its end is no part of it.
    fn name_part(&mut self) {
        let start = self.at;
        self.skip(in_name);
        while self.at > start + 1 && matches!(self.chars[self.at - 1], '-' | '.') {
            self.at -= 1;
        }
    }
}
