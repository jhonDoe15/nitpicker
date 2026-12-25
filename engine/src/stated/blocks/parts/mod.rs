pub mod java;
pub mod script;

use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Name,
    Binding,
    Property,
    Declared,
    Type,
    Fixed,
    Template,
    This,
    Super,
    Member,
    Index,
    Call,
    New,
    Wrapped,
    Function,
    DeclaredFunction,
    Class,
    Compute,
    Logic,
    Minus,
    Void,
    Delete,
    Unary,
    Update,
    Set,
    Change,
    List,
    Pair,
    Pattern,
    Markup,
    Parameters,
    Declaration,
    Declarator,
    Expression,
    Return,
    Throw,
    If,
    Loop,
    Switch,
    Case,
    Default,
    Rule,
    Test,
    Try,
    Catch,
    Finally,
    Block,
    Held,
    Break,
    Continue,
    Jump,
    Empty,
    Other,
}

#[derive(Debug)]
pub struct Part {
    pub kind: Kind,
    pub from: usize,
    pub to: usize,
    parent: usize,
    after: usize,
}

#[derive(Default, Debug)]
pub struct Tree {
    parts: Vec<Part>,
    open: Vec<usize>,
}

pub type At = usize;

impl Tree {
    pub fn open(&mut self, kind: Kind, span: Range<usize>) {
        let at = self.parts.len();
        let parent = self.open.last().copied().unwrap_or(at);
        self.parts.push(Part {
            kind,
            from: span.start,
            to: span.end,
            parent,
            after: at + 1,
        });
        self.open.push(at);
    }

    pub fn close(&mut self) {
        if let Some(at) = self.open.pop() {
            self.parts[at].after = self.parts.len();
        }
    }

    pub fn leaf(&mut self, kind: Kind, span: Range<usize>) {
        self.open(kind, span);
        self.close();
    }

    pub fn len(&self) -> usize {
        self.parts.len()
    }

    pub fn part(&self, at: At) -> &Part {
        &self.parts[at]
    }

    pub fn kind(&self, at: At) -> Kind {
        self.parts[at].kind
    }

    pub fn is(&self, at: At, kinds: &[Kind]) -> bool {
        kinds.contains(&self.kind(at))
    }

    pub fn parent(&self, at: At) -> Option<At> {
        Some(self.parts[at].parent).filter(|parent| *parent != at)
    }

    pub fn above(&self, at: At) -> impl Iterator<Item = At> + '_ {
        std::iter::successors(self.parent(at), |held| self.parent(*held))
    }

    pub fn children(&self, at: At) -> impl Iterator<Item = At> + '_ {
        let end = self.parts[at].after;
        let first = Some(at + 1).filter(|next| *next < end);
        std::iter::successors(first, move |next| {
            Some(self.parts[*next].after).filter(|next| *next < end)
        })
    }

    pub fn child(&self, at: At, number: usize) -> Option<At> {
        self.children(at).nth(number)
    }

    pub fn last_child(&self, at: At) -> Option<At> {
        self.children(at).last()
    }

    pub fn within(&self, at: At) -> Range<At> {
        at..self.parts[at].after
    }

    pub fn own(&self, at: At, stop: &'static [Kind]) -> impl Iterator<Item = At> + '_ {
        let end = self.parts[at].after;
        let step = move |held: &At| {
            let closed = *held != at && stop.contains(&self.kind(*held));
            Some(if closed { self.parts[*held].after } else { held + 1 }).filter(|next| *next < end)
        };
        std::iter::successors(Some(at), step)
    }

    pub fn has(&self, at: At, kinds: &[Kind]) -> bool {
        self.within(at).any(|held| self.is(held, kinds))
    }

    pub fn bare(&self, mut at: At) -> At {
        while self.kind(at) == Kind::Wrapped {
            match self.child(at, 0) {
                Some(inner) => at = inner,
                None => return at,
            }
        }
        at
    }
}

pub const FUNCTIONS: &[Kind] = &[Kind::Function, Kind::DeclaredFunction, Kind::Class];
