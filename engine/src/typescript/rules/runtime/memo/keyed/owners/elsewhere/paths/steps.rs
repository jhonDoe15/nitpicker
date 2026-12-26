//! Ported from `elsewhere/paths/steps.mts`: where a value can go next, and the walk that keeps count of it.
use super::super::local_names::{LocalNames, bound_names};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub const PASSING_OPERATORS: [u32; 4] = [
    k::AMPERSAND_AMPERSAND_TOKEN,
    k::BAR_BAR_TOKEN,
    k::COMMA_TOKEN,
    k::QUESTION_QUESTION_TOKEN,
];
pub const PASSING: [u32; 12] = [
    k::PARENTHESIZED_EXPRESSION,
    k::AS_EXPRESSION,
    k::TYPE_ASSERTION_EXPRESSION,
    k::SATISFIES_EXPRESSION,
    k::NON_NULL_EXPRESSION,
    k::AWAIT_EXPRESSION,
    k::ARRAY_LITERAL_EXPRESSION,
    k::OBJECT_LITERAL_EXPRESSION,
    k::PROPERTY_ASSIGNMENT,
    k::SHORTHAND_PROPERTY_ASSIGNMENT,
    k::SPREAD_ASSIGNMENT,
    k::SPREAD_ELEMENT,
];
pub const ENDING: [u32; 15] = [
    k::CASE_CLAUSE,
    k::DO_STATEMENT,
    k::EXPRESSION_STATEMENT,
    k::FOR_IN_STATEMENT,
    k::FOR_OF_STATEMENT,
    k::IF_STATEMENT,
    k::POSTFIX_UNARY_EXPRESSION,
    k::PREFIX_UNARY_EXPRESSION,
    k::SWITCH_STATEMENT,
    k::TEMPLATE_SPAN,
    k::THROW_STATEMENT,
    k::TYPE_OF_EXPRESSION,
    k::TYPE_QUERY,
    k::VOID_EXPRESSION,
    k::WHILE_STATEMENT,
];

/// Where a value goes next: other nodes, makers that hold it, and nodes that count only when they surely keep it.
#[derive(Default)]
pub struct Next {
    pub values: Vec<At>,
    pub holders: Vec<At>,
    pub guesses: Vec<At>,
}

/// Why a value can't be followed: something lasting has it, or nobody can tell.
#[derive(Clone, Copy, PartialEq)]
pub enum Stop {
    Kept,
    Unknown,
}
pub type Step = Result<Next, Stop>;

pub fn ends() -> Step {
    Ok(Next::default())
}

pub fn goes_to(values: Vec<At>) -> Step {
    Ok(Next {
        values,
        ..Next::default()
    })
}

pub fn held_by(holder: Option<At>) -> Step {
    holder
        .map(|holder| Next {
            holders: vec![holder],
            ..Next::default()
        })
        .ok_or(Stop::Unknown)
}

pub type Files = HashMap<Rc<str>, LocalNames>;
pub type Place = (Rc<str>, u32);

pub fn place_of(node: &At) -> Place {
    (Rc::clone(&node.path), node.index)
}

/// The walk over the nodes a created value reaches, in the file that creates it and in the functions it goes into.
pub struct Paths<'n> {
    pub seen: HashSet<Place>,
    /// The nodes that were reached only through a function whose result is what counts.
    pub guessed: HashSet<Place>,
    pub entered: HashSet<Place>,
    pub types: &'n mut Types,
    pub files: &'n mut Files,
}

impl Paths<'_> {
    pub fn names(&mut self, near: &At) -> &mut LocalNames {
        self.files.entry(Rc::clone(&near.path)).or_default()
    }

    /// `usesOfNames`: a name that no function declares, or that a loop never lets go, keeps the value.
    pub fn uses_of_names(&mut self, name: Option<At>, near: &At) -> Result<Vec<At>, Stop> {
        let mut values = Vec::new();
        for bound in bound_names(&name.ok_or(Stop::Unknown)?) {
            values.extend(
                self.names(near)
                    .uses_of(&bound, near)
                    .ok_or(Stop::Kept)?
                    .iter()
                    .cloned(),
            );
        }
        Ok(values)
    }

    pub fn named_step(&mut self, name: Option<At>, near: &At) -> Step {
        goes_to(self.uses_of_names(name, near)?)
    }

    pub fn local_step(&mut self, object: &At) -> Step {
        if self.names(object).is_made_here(object) {
            return self.named_step(Some(object.clone()), object);
        }
        Err(if self.names(object).is_outer(object) {
            Stop::Kept
        } else {
            Stop::Unknown
        })
    }
}
