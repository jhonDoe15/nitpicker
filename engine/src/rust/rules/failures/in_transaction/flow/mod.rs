mod ascent;
mod walk;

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
    pub unless: Vec<usize>,
}

pub struct Walker<'a, 'f> {
    pub file: &'a File<'f>,
    pub scope: &'a Scope,
    pub effects: &'a HashMap<u32, Effect>,
    pub choices: &'a HashMap<u32, Choice>,
    pub has_failed: bool,
    pub gives_result: bool,
}

impl Flow {
    pub fn leaves(&self) -> bool {
        self.stops && !self.goes_on()
    }

    fn goes_on(&self) -> bool {
        self.commit.is_some() || self.returns || self.jump.is_some()
    }

    fn is_final(&self) -> bool {
        self.stops || self.commit.is_some() || self.returns
    }

    fn then(mut self, next: Flow) -> Flow {
        self.unless.extend(next.unless);
        Flow { unless: self.unless, tells: self.tells || next.tells, ..next }
    }
}
