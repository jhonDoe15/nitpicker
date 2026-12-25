//! The compiler's scanner, as far as a config file needs it: strings with their escapes, numbers, names, comments.

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Open(char),
    Close(char),
    Colon,
    Comma,
    Minus,
    Text(String),
    Number(f64),
    Name(String),
    Other(String),
    End,
}

const PUNCTUATION: [&str; 24] = [
    "...", ">>>", "===", "!==", "**", "&&", "||", "??", "?.", "==", "!=", "<=", ">=", "<<", ">>", "++", "--", "=>",
    "+=", "-=", "*=", "/=", "|=", "&=",
];

struct Scanner<'t> {
    text: &'t [char],
    at: usize,
    broken: bool,
}

impl Scanner<'_> {
    fn peek(&self, by: usize) -> Option<char> {
        self.text.get(self.at + by).copied()
    }

    fn trivia(&mut self) {
        while let Some(character) = self.peek(0) {
            match (character, self.peek(1)) {
                (character, _) if character.is_whitespace() || character == '\u{feff}' => self.at += 1,
                ('/', Some('/')) => {
                    while self
                        .peek(0)
                        .is_some_and(|character| !matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
                    {
                        self.at += 1;
                    }
                }
                ('/', Some('*')) => {
                    self.at += 2;
                    while self.peek(0).is_some() && !(self.peek(0) == Some('*') && self.peek(1) == Some('/')) {
                        self.at += 1;
                    }
                    if self.peek(0).is_none() {
                        self.broken = true;
                    }
                    self.at = (self.at + 2).min(self.text.len());
                }
                _ => return,
            }
        }
    }

    fn hex(&mut self, digits: usize) -> Option<char> {
        let text: String = self.text.get(self.at..self.at + digits)?.iter().collect();
        let code = u32::from_str_radix(&text, 16).ok()?;
        self.at += digits;
        char::from_u32(code)
    }

    fn escape(&mut self) -> Option<char> {
        let character = self.peek(0)?;
        self.at += 1;
        Some(match character {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'v' => '\u{b}',
            '0' if !self.peek(0).is_some_and(|next| next.is_ascii_digit()) => '\0',
            'x' => return self.hex(2).or(Some('x')),
            'u' if self.peek(0) == Some('{') => {
                let end = (self.at..self.text.len()).find(|index| self.text[*index] == '}')?;
                let text: String = self.text[self.at + 1..end].iter().collect();
                self.at = end + 1;
                return u32::from_str_radix(&text, 16).ok().and_then(char::from_u32);
            }
            'u' => return self.hex(4).or(Some('u')),
            '\r' => {
                if self.peek(0) == Some('\n') {
                    self.at += 1;
                }
                return None;
            }
            '\n' | '\u{2028}' | '\u{2029}' => return None,
            other => other,
        })
    }

    fn string(&mut self, quote: char) -> Token {
        self.at += 1;
        let mut found = String::new();
        loop {
            match self.peek(0) {
                None | Some('\n' | '\r') => {
                    self.broken = true;
                    break;
                }
                Some(character) if character == quote => {
                    self.at += 1;
                    break;
                }
                Some('\\') => {
                    self.at += 1;
                    found.extend(self.escape());
                }
                Some(character) => {
                    found.push(character);
                    self.at += 1;
                }
            }
        }
        Token::Text(found)
    }

    /// A template literal, read whole: its substitutions are skipped by brace depth.
    fn template(&mut self) -> Token {
        let start = self.at;
        self.at += 1;
        let mut depth = 0usize;
        loop {
            match self.peek(0) {
                None => {
                    self.broken = true;
                    break;
                }
                Some('\\') => self.at += 2,
                Some('`') if depth == 0 => {
                    self.at += 1;
                    break;
                }
                Some('$') if self.peek(1) == Some('{') => {
                    depth += 1;
                    self.at += 2;
                }
                Some('}') if depth > 0 => {
                    depth -= 1;
                    self.at += 1;
                }
                Some(_) => self.at += 1,
            }
        }
        self.at = self.at.min(self.text.len());
        Token::Other(self.text[start..self.at].iter().collect())
    }

    fn number(&mut self) -> Token {
        let start = self.at;
        while let Some(character) = self.peek(0) {
            let sign = matches!(character, '+' | '-')
                && matches!(self.text[self.at - 1], 'e' | 'E')
                && !self.hex_prefix(start);
            if !(character.is_ascii_alphanumeric() || character == '.' || character == '_' || sign) {
                break;
            }
            self.at += 1;
        }
        let text: String = self.text[start..self.at]
            .iter()
            .filter(|character| **character != '_')
            .collect();
        let lower = text.to_ascii_lowercase();
        let radix = |prefix: &str, radix: u32| {
            lower
                .strip_prefix(prefix)
                .and_then(|digits| u64::from_str_radix(digits, radix).ok())
                .map(|value| value as f64)
        };
        let value = radix("0x", 16)
            .or_else(|| radix("0o", 8))
            .or_else(|| radix("0b", 2))
            .or_else(|| text.parse::<f64>().ok());
        value.map_or_else(
            || {
                self.broken = true;
                Token::Other(text)
            },
            Token::Number,
        )
    }

    fn hex_prefix(&self, start: usize) -> bool {
        self.text.get(start) == Some(&'0') && matches!(self.text.get(start + 1), Some('x' | 'X'))
    }

    fn token(&mut self) -> Token {
        self.trivia();
        let Some(character) = self.peek(0) else {
            return Token::End;
        };
        match character {
            '{' | '[' | '(' => {
                self.at += 1;
                Token::Open(character)
            }
            '}' | ']' | ')' => {
                self.at += 1;
                Token::Close(character)
            }
            ':' => self.single(Token::Colon),
            ',' => self.single(Token::Comma),
            '-' if self.peek(1) != Some('-') && self.peek(1) != Some('=') => self.single(Token::Minus),
            '"' | '\'' => self.string(character),
            '`' => self.template(),
            '.' if self.peek(1).is_some_and(|next| next.is_ascii_digit()) => self.number(),
            digit if digit.is_ascii_digit() => self.number(),
            letter if letter.is_alphabetic() || letter == '_' || letter == '$' => {
                let start = self.at;
                while self
                    .peek(0)
                    .is_some_and(|next| next.is_alphanumeric() || next == '_' || next == '$')
                {
                    self.at += 1;
                }
                Token::Name(self.text[start..self.at].iter().collect())
            }
            _ => {
                let rest: String = self.text[self.at..(self.at + 3).min(self.text.len())].iter().collect();
                let found = PUNCTUATION
                    .iter()
                    .find(|written| rest.starts_with(**written))
                    .map_or_else(|| character.to_string(), |written| written.to_string());
                if !"=<>!+*/%&|^~?.;@#`".contains(character) {
                    self.broken = true;
                }
                self.at += found.chars().count();
                Token::Other(found)
            }
        }
    }

    fn single(&mut self, token: Token) -> Token {
        self.at += 1;
        token
    }
}

/// The tokens of the text, and whether the scanner met an error on the way.
pub fn tokens(text: &str) -> (Vec<Token>, bool) {
    let characters: Vec<char> = text.chars().collect();
    let mut scanner = Scanner {
        text: &characters,
        at: 0,
        broken: false,
    };
    let mut found = Vec::new();
    loop {
        let token = scanner.token();
        if token == Token::End {
            return (found, scanner.broken);
        }
        found.push(token);
    }
}
