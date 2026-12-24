#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    Word,
    Name,
    Text,
    Symbol,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
}

impl Token {
    pub fn is(&self, word: &str) -> bool {
        matches!(self.kind, Kind::Word | Kind::Symbol) && self.text == word
    }
}

pub type Statement = Vec<Token>;

struct Reader<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    line: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<char> {
        let found = self.chars.next();
        self.line += usize::from(found == Some('\n'));
        found
    }

    fn peek(&mut self) -> Option<char> {
        self.chars.peek().copied()
    }

    fn line_comment(&mut self) {
        while self.peek().is_some_and(|next| next != '\n') {
            self.next();
        }
    }

    fn block_comment(&mut self) {
        let mut depth = 1;
        while depth > 0 {
            match self.next() {
                Some('*') if self.peek() == Some('/') => {
                    self.next();
                    depth -= 1;
                }
                Some('/') if self.peek() == Some('*') => {
                    self.next();
                    depth += 1;
                }
                Some(_) => {}
                None => return,
            }
        }
    }

    fn quoted(&mut self, close: char, escapes: bool) -> String {
        let mut text = String::new();
        while let Some(next) = self.next() {
            if escapes && next == '\\' {
                text.extend(self.next());
            } else if next == close {
                if self.peek() != Some(close) {
                    break;
                }
                self.next();
                text.push(close);
            } else {
                text.push(next);
            }
        }
        text
    }

    fn word(&mut self, first: char) -> String {
        let mut text = String::from(first);
        while let Some(next) = self
            .peek()
            .filter(|next| next.is_alphanumeric() || matches!(next, '_' | '$'))
        {
            text.push(next);
            self.next();
        }
        text.to_lowercase()
    }

    fn dollar(&mut self) -> Option<String> {
        let mut ahead = self.chars.clone();
        let mut tag = String::from("$");
        loop {
            match ahead.next() {
                Some('$') => break,
                Some(next)
                    if next == '_'
                        || next.is_alphabetic()
                        || (tag.len() > 1 && next.is_numeric()) =>
                {
                    tag.push(next)
                }
                _ => return None,
            }
        }
        tag.push('$');
        for _ in 1..tag.len() {
            self.next();
        }
        let mut body = String::new();
        while let Some(next) = self.next() {
            body.push(next);
            if body.ends_with(&tag) {
                body.truncate(body.len() - tag.len());
                break;
            }
        }
        Some(body)
    }
}

pub fn statements(source: &str) -> Vec<Statement> {
    let mut reader = Reader {
        chars: source.trim_start_matches('\u{feff}').chars().peekable(),
        line: 1,
    };
    let mut found = Vec::new();
    let mut current: Statement = Vec::new();
    while let Some(next) = reader.next() {
        let line = reader.line;
        let token = |kind, text| Token { kind, text, line };
        match next {
            '-' if reader.peek() == Some('-') => reader.line_comment(),
            '/' if reader.peek() == Some('*') => {
                reader.next();
                reader.block_comment();
            }
            '\'' => {
                let escapes = current.last().is_some_and(|last| last.is("e"));
                let text = reader.quoted('\'', escapes);
                current.push(token(Kind::Text, text));
            }
            '"' | '`' => {
                let text = reader.quoted(next, false);
                current.push(token(Kind::Name, text));
            }
            '$' => match reader.dollar() {
                Some(body) => current.push(token(Kind::Text, body)),
                None => current.push(token(Kind::Symbol, "$".to_string())),
            },
            ';' => {
                if !current.is_empty() {
                    found.push(std::mem::take(&mut current));
                }
            }
            _ if next.is_alphanumeric() || next == '_' => {
                let text = reader.word(next);
                current.push(token(Kind::Word, text));
            }
            _ if next.is_whitespace() => {}
            _ => current.push(token(Kind::Symbol, next.to_string())),
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    found
}

pub fn up_section(source: &str) -> &str {
    let mut at = 0;
    for line in source.split_inclusive('\n') {
        let marker = line.trim().to_lowercase();
        if [
            "-- +goose down",
            "-- migrate:down",
            "-- +migrate down",
            "--//@undo",
        ]
        .iter()
        .any(|down| marker.starts_with(down))
        {
            return &source[..at];
        }
        at += line.len();
    }
    source
}
