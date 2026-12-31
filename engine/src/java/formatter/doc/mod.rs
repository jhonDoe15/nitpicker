//! The document between the syntax and the text: tokens, spaces and breaks in levels, each of which is either laid out
//! on one line or broken.
mod attached;
mod build;
mod comments;
mod explore;
mod layout;
mod output;

pub use build::{Builder, Op};
pub use explore::{AsLast, Manner, Opening};
pub use layout::Layout;
pub use output::Output;

/// What a break looked at later decides: whether it was taken.
pub type Tag = usize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Indent {
    Const(i32),
    If(Tag, i32, i32),
}

pub const ZERO: Indent = Indent::Const(0);

impl Indent {
    pub fn resolve(self, taken: &[bool]) -> i32 {
        match self {
            Indent::Const(columns) => columns,
            Indent::If(tag, then, _) if taken[tag] => then,
            Indent::If(_, _, otherwise) => otherwise,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    /// Broken when the level is.
    Unified,
    /// Broken when what follows does not fit.
    Independent,
    Forced,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Break {
    pub fill: Fill,
    pub flat: &'static str,
    pub indent: Indent,
    pub tag: Option<Tag>,
    /// Whether the column limit of its level holds for it.
    pub is_limited: bool,
}

pub const FORCED: Break = Break {
    fill: Fill::Forced,
    flat: "",
    indent: ZERO,
    tag: None,
    is_limited: false,
};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Blank {
    Yes,
    No,
    Preserve,
    /// Wanted when one of the breaks was taken.
    If(Vec<Tag>),
}

impl Blank {
    pub fn merged(self, other: Blank) -> Blank {
        match (self, other) {
            (Blank::If(mut tags), Blank::If(others)) => {
                tags.extend(others);
                Blank::If(tags)
            }
            (Blank::If(_), other) => other,
            (own, _) => own,
        }
    }

    pub fn is_wanted(&self, taken: &[bool]) -> Option<bool> {
        match self {
            Blank::Yes => Some(true),
            Blank::No => Some(false),
            Blank::Preserve => None,
            Blank::If(tags) => tags.iter().any(|tag| taken[*tag]).then_some(true),
        }
    }
}
