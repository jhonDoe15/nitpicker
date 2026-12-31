//! A Java file as Checkstyle's syntax tree: the token names, nesting and positions its `-t` option prints, built from
//! the parsed file. The layout checks read it, because Checkstyle defines them on these tokens.
mod build;
mod declarations;
mod expressions;
mod statements;
mod types;

use crate::engine::source::SourceFile;

pub type Id = usize;

pub struct Token {
    pub kind: &'static str,
    /// The byte offset the token starts at; a token without text of its own starts where its first child does.
    pub start: usize,
    /// The byte offset after the token's own text, `start` for a token without text.
    pub end: usize,
    pub parent: Option<Id>,
    pub children: Vec<Id>,
    /// The place among the children of the parent.
    place: usize,
}

pub struct Tree<'f> {
    pub text: &'f str,
    tokens: Vec<Token>,
}

impl<'f> Tree<'f> {
    /// `None` when the file holds something the tree cannot show the way Checkstyle does.
    pub fn of(file: &'f SourceFile) -> Option<Self> {
        let tokens = build::tokens(file)?;
        Some(Tree {
            text: &file.text,
            tokens,
        })
    }

    pub fn ids(&self) -> std::ops::Range<Id> {
        0..self.tokens.len()
    }

    pub fn token(&self, id: Id) -> &Token {
        &self.tokens[id]
    }

    pub fn kind(&self, id: Id) -> &'static str {
        self.tokens[id].kind
    }

    pub fn text(&self, id: Id) -> &'f str {
        &self.text[self.tokens[id].start..self.tokens[id].end]
    }

    pub fn children(&self, id: Id) -> &[Id] {
        &self.tokens[id].children
    }

    pub fn parent(&self, id: Id) -> Option<Id> {
        self.tokens[id].parent
    }

    pub fn parent_kind(&self, id: Id) -> &'static str {
        self.parent(id).map_or("", |parent| self.kind(parent))
    }

    pub fn next(&self, id: Id) -> Option<Id> {
        let token = &self.tokens[id];
        self.children(token.parent?).get(token.place + 1).copied()
    }

    pub fn previous(&self, id: Id) -> Option<Id> {
        let token = &self.tokens[id];
        self.children(token.parent?).get(token.place.checked_sub(1)?).copied()
    }

    pub fn first(&self, id: Id) -> Option<Id> {
        self.children(id).first().copied()
    }

    pub fn last(&self, id: Id) -> Option<Id> {
        self.children(id).last().copied()
    }

    pub fn child(&self, id: Id, kind: &str) -> Option<Id> {
        self.children(id)
            .iter()
            .copied()
            .find(|child| self.kind(*child) == kind)
    }
}
