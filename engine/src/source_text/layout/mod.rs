mod python;
mod statements;

pub use python::python;
pub use statements::layout as statements;

pub const NEWLINE: &str = "\u{2}n";
pub const INDENT: &str = "\u{2}i";
pub const DEDENT: &str = "\u{2}d";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Word,
    Op,
    Text,
    Piece,
    Number,
    Regex,
    Comment,
    Continuation,
    Layout,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
    pub joined: bool,
    pub template: bool,
    pub header_close: bool,
    pub inline_body: bool,
}

impl Token {
    pub fn new(kind: Kind, text: String, line: usize) -> Token {
        Token {
            kind,
            text,
            line,
            joined: false,
            template: false,
            header_close: false,
            inline_body: false,
        }
    }

    pub fn is_op(&self, texts: &[&str]) -> bool {
        self.kind == Kind::Op && texts.contains(&self.text.as_str())
    }
}

#[derive(Default)]
pub struct Layout {
    pub out: Vec<Token>,
    pub pending: Vec<Token>,
    pub previous: Option<Token>,
}

impl Layout {
    pub fn newline(&mut self, line: usize, inline_body: bool) {
        if self.out.last().is_some_and(|last| last.text != NEWLINE) {
            let mut token = Token::new(Kind::Layout, NEWLINE.to_string(), line);
            token.inline_body = inline_body;
            self.out.push(token);
        }
    }

    pub fn flush_comments(&mut self) {
        self.out.append(&mut self.pending);
    }

    pub fn starts_new_line(&self, token: &Token) -> bool {
        self.previous
            .as_ref()
            .is_some_and(|previous| token.line > previous.line)
            && !token.joined
    }
}
