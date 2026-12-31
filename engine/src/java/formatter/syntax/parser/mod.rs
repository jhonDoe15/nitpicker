mod creation;
mod declarations;
mod expressions;
mod parts;
mod statements;
mod types;

pub use expressions::precedence;

use super::{Child, Node, NodeKind};
use crate::java::formatter::input::{Input, Kind};

const MAX_DEPTH: usize = 400;
/// The longest chain of operators or calls. Each link is a level of the tree.
pub const MAX_CHAIN: usize = 2000;

const RESERVED: [&str; 53] = [
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
];

pub const PRIMITIVES: [&str; 9] = [
    "boolean", "byte", "short", "int", "long", "char", "float", "double", "void",
];

pub fn is_reserved(word: &str) -> bool {
    RESERVED.contains(&word)
}

pub fn is_primitive(word: &str) -> bool {
    PRIMITIVES.contains(&word)
}

const MODIFIERS: [&str; 13] = [
    "public",
    "protected",
    "private",
    "abstract",
    "static",
    "final",
    "transient",
    "volatile",
    "synchronized",
    "native",
    "strictfp",
    "default",
    "sealed",
];

pub struct Parser<'i, 't> {
    pub input: &'i Input<'t>,
    pub at: usize,
    depth: usize,
    /// For each `(`, the token of its `)`.
    closing: Vec<usize>,
    /// The arrow behind the labels of the case that is read.
    pub case_arrow: usize,
    /// The words of the modifiers that were read last.
    pub modifier_words: Vec<&'t str>,
}

/// The tree of a file that has the shape of Java.
pub fn parse<'t>(input: &Input<'t>) -> Option<Node<'t>> {
    let mut parser = Parser {
        input,
        at: 0,
        depth: 0,
        closing: closing(input)?,
        case_arrow: 0,
        modifier_words: Vec::new(),
    };
    parser.file()
}

fn closing(input: &Input) -> Option<Vec<usize>> {
    let mut closing = vec![0; input.tokens.len()];
    let mut open = Vec::new();
    for (at, token) in input.tokens.iter().enumerate() {
        match input.of(token.tok) {
            "(" => open.push(at),
            ")" => closing[open.pop()?] = at,
            _ => {}
        }
    }
    open.is_empty().then_some(closing)
}

impl<'t> Parser<'_, 't> {
    pub fn text_at(&self, at: usize) -> &'t str {
        self.input.tokens.get(at).map_or("", |token| self.input.of(token.tok))
    }

    pub fn kind_at(&self, at: usize) -> Kind {
        self.input
            .tokens
            .get(at)
            .map_or(Kind::End, |token| self.input.toks[token.tok].kind)
    }

    pub fn text(&self) -> &'t str {
        self.text_at(self.at)
    }

    pub fn start(&self) -> usize {
        self.input
            .tokens
            .get(self.at)
            .map_or(self.input.text.len(), |token| self.input.toks[token.tok].start)
    }

    /// Where the token before this one ends.
    pub fn end(&self) -> usize {
        self.at
            .checked_sub(1)
            .map_or(0, |at| self.input.toks[self.input.tokens[at].tok].end)
    }

    pub fn node(&self, start: usize, kind: NodeKind<'t>) -> Node<'t> {
        Node {
            start,
            end: self.end(),
            kind,
        }
    }

    pub fn child(&self, start: usize, kind: NodeKind<'t>) -> Child<'t> {
        Box::new(self.node(start, kind))
    }

    pub fn closing(&self) -> usize {
        self.closing_of(self.at)
    }

    pub fn closing_of(&self, at: usize) -> usize {
        self.closing[at]
    }

    pub fn is_lambda_arrow(&self, at: usize) -> bool {
        at != self.case_arrow && self.is_at(at, "->")
    }

    /// Whether signs without space between them, or a word, come from a token on.
    pub fn is_at(&self, at: usize, text: &str) -> bool {
        if self.text_at(at) == text {
            return true;
        }
        let Some(token) = self.input.tokens.get(at) else {
            return false;
        };
        let tok = self.input.toks[token.tok];
        tok.kind == Kind::Sign && text.len() > 1 && self.input.text[tok.start..].starts_with(text)
    }

    pub fn is(&self, text: &str) -> bool {
        self.is_at(self.at, text)
    }

    pub fn takes(&mut self, text: &str) -> bool {
        let is_there = self.is(text);
        if is_there {
            let signs = if self.kind_at(self.at) == Kind::Sign {
                text.len()
            } else {
                1
            };
            self.at += signs;
        }
        is_there
    }

    pub fn expect(&mut self, text: &str) -> Option<()> {
        self.takes(text).then_some(())
    }

    pub fn is_name_at(&self, at: usize) -> bool {
        self.kind_at(at) == Kind::Word && !RESERVED.contains(&self.text_at(at))
    }

    pub fn is_name(&self) -> bool {
        self.is_name_at(self.at)
    }

    pub fn name(&mut self) -> Option<&'t str> {
        (self.is_name() && !self.is("_")).then(|| self.any_word())
    }

    pub fn any_word(&mut self) -> &'t str {
        self.at += 1;
        self.text_at(self.at - 1)
    }

    pub fn deeper<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        self.depth += 1;
        let result = (self.depth <= MAX_DEPTH).then(|| read(self)).flatten();
        self.depth -= 1;
        result
    }

    /// Goes back when the read finds nothing.
    pub fn attempt<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let from = self.at;
        let result = read(self);
        if result.is_none() {
            self.at = from;
        }
        result
    }

    pub fn separated<T>(&mut self, sign: &str, mut read: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let mut items = vec![read(self)?];
        while self.takes(sign) {
            items.push(read(self)?);
        }
        Some(items)
    }

    pub fn qualified(&mut self) -> Option<Child<'t>> {
        let start = self.start();
        let name = self.name()?;
        let mut node = self.child(start, NodeKind::Identifier(name));
        while self.is(".")
            && (self.is_name_at(self.at + 1) || self.is_at(self.at + 1, "*"))
            && !self.is_at(self.at + 1, "_")
        {
            self.at += 1;
            let name = self.any_word();
            node = self.child(start, NodeKind::Select(node, name));
        }
        Some(node)
    }
}
