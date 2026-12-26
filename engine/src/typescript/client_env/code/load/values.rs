use super::super::super::apps::names::Source;
use super::super::module::Env;
use std::collections::BTreeMap;

/// A variable whose absence led to a value, and where it is read.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Cause {
    pub name: String,
    pub file: String,
    pub place: (usize, usize),
    pub source: Source,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum State {
    Undefined,
    Null,
    Bool(bool),
    Number(usize),
    /// A number above zero.
    Positive,
    Text(String),
    /// Some object, function or text that is not empty.
    Present,
    Env(Env),
    /// The keys of a schema, and whether it can do without each.
    Schema(Vec<(String, bool)>),
    /// What `safeParse` gave; its causes are why it failed.
    Parsed,
    Object(BTreeMap<String, Val>),
    List(Vec<Val>),
    /// A list that code adds to, and whether it surely has entries by now; its causes are why.
    Growing(bool),
    /// The promise of an `async` function that throws; its causes are why.
    Rejected,
    Unknown,
}

impl State {
    pub fn is_nothing(&self) -> bool {
        matches!(self, State::Undefined | State::Null)
    }
}

/// A value as far as it is certain in a browser without the variables that the bundler leaves out.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Val {
    pub state: State,
    pub causes: Vec<Cause>,
}

impl Val {
    pub fn of(state: State) -> Val {
        Val {
            state,
            causes: Vec::new(),
        }
    }

    pub fn unknown() -> Val {
        Val::of(State::Unknown)
    }

    pub fn truthy(truth: bool) -> Val {
        Val::of(State::Bool(truth))
    }

    pub fn because(mut self, causes: &[Cause]) -> Val {
        self.causes.extend_from_slice(causes);
        self
    }

    /// The value came about under a condition, which explains it only when nothing nearer does.
    pub fn under(self, condition: &[Cause]) -> Val {
        if self.causes.is_empty() {
            self.because(condition)
        } else {
            self
        }
    }

    pub fn truth(&self) -> Option<bool> {
        match &self.state {
            State::Undefined | State::Null => Some(false),
            State::Bool(truth) => Some(*truth),
            State::Number(number) => Some(*number != 0),
            State::Text(text) => Some(!text.is_empty()),
            State::Unknown => None,
            _ => Some(true),
        }
    }

    pub fn is_undefined(&self) -> bool {
        matches!(self.state, State::Undefined)
    }

    pub fn is_nothing(&self) -> bool {
        self.state.is_nothing()
    }
}

/// Loading stops here, for want of these variables.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Thrown(pub Vec<Cause>);

impl Thrown {
    /// The variable that a throw is about is the one tested last: a test further out only says whether to check.
    pub fn under(self, condition: &[Cause]) -> Thrown {
        if self.0.is_empty() {
            Thrown(condition.to_vec())
        } else {
            self
        }
    }
}

pub type Evaluated = Result<Val, Thrown>;
