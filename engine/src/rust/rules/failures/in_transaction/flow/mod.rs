mod ascent;
mod known;
mod onward;
mod walk;

pub use known::Known;
pub use onward::Onward;

use super::facts::Doubt;
use super::follow::Choice;
use super::scope::{File, Scope};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Stops,
    StopsWith(usize),
    Commits,
}

#[derive(Clone, Debug, Default)]
pub struct Flow {
    pub commit: Option<u32>,
    pub returns: bool,
    pub tells: bool,
    pub gives_error: bool,
    pub stops: bool,
    pub jump: Option<u32>,
    pub before_the_jump: Vec<Doubt<u32>>,
    pub unless: Vec<Doubt<u32>>,
}

pub struct Walker<'a, 'f> {
    pub file: &'a File<'f>,
    pub scope: &'a Scope,
    pub effects: &'a HashMap<u32, Effect>,
    pub choices: &'a HashMap<u32, Choice>,
    pub has_failed: bool,
    pub gives_result: bool,
    pub known: Known<'a, 'f>,
}

impl Flow {
    pub fn leaves(&self) -> bool {
        self.stops && !self.goes_on()
    }

    fn waits_for_a_statement(&self) -> bool {
        self.unless.iter().any(Doubt::is_about_a_statement)
    }

    fn goes_on(&self) -> bool {
        self.commit.is_some() || self.returns || self.jump.is_some()
    }

    fn is_final(&self) -> bool {
        self.stops || self.commit.is_some() || self.returns
    }

    fn then(mut self, next: Flow) -> Flow {
        self.unless.extend(next.unless);
        Flow {
            unless: self.unless,
            tells: self.tells || next.tells,
            ..next
        }
    }
}
