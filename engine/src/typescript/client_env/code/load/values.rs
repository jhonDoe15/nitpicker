use super::super::module::Env;
use std::collections::HashMap;

/// A variable whose absence led to a value, and where it is read.
#[derive(Clone)]
pub struct Cause {
    pub name: String,
    pub file: String,
    pub place: (usize, usize),
}

#[derive(Clone)]
pub enum State {
    Undefined,
    Bool(bool),
    Text(String),
    Env(Env),
    /// The keys that a schema cannot do without.
    Schema(Vec<String>),
    /// What `safeParse` gave; its causes are why it failed.
    Parsed,
    Object(HashMap<String, Val>),
    Unknown,
}

/// A value as far as it is certain in a browser without the variables that the bundler leaves out.
#[derive(Clone)]
pub struct Val {
    pub state: State,
    pub causes: Vec<Cause>,
}

impl Val {
    pub fn of(state: State) -> Val {
        Val { state, causes: Vec::new() }
    }

    pub fn unknown() -> Val {
        Val::of(State::Unknown)
    }

    pub fn because(mut self, causes: &[Cause]) -> Val {
        self.causes.extend_from_slice(causes);
        self
    }

    pub fn truth(&self) -> Option<bool> {
        match &self.state {
            State::Undefined => Some(false),
            State::Bool(truth) => Some(*truth),
            State::Text(text) => Some(!text.is_empty()),
            State::Env(_) | State::Schema(_) | State::Parsed | State::Object(_) => Some(true),
            State::Unknown => None,
        }
    }

    pub fn is_undefined(&self) -> bool {
        matches!(self.state, State::Undefined)
    }
}

/// Loading stops here, for want of these variables.
pub struct Thrown(pub Vec<Cause>);

pub type Evaluated = Result<Val, Thrown>;
