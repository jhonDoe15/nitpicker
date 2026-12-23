use super::facts::{Check, Field, Value};

#[derive(Clone, Debug)]
pub enum Step {
    Write { field: String, line: usize, value: Value, other_instance: bool },
    Read(String),
    Call { own: Option<String>, may_throw: bool },
    Suspend,
    Assume(Vec<Check>),
    Branch(Vec<Step>, Vec<Step>),
    Choice(Vec<Vec<Step>>),
    Loop(Vec<Step>),
    Try { body: Vec<Step>, handlers: Vec<Vec<Step>>, last: Vec<Step> },
    Return,
    Throw,
    Break,
    Continue,
}

#[derive(Clone, Debug, Default)]
pub struct Body {
    pub name: String,
    pub line: usize,
    pub construction: bool,
    pub deferred: bool,
    pub parameters: usize,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug)]
pub struct Declared {
    pub name: String,
    pub kind: super::facts::OwnerKind,
    pub line: usize,
    pub extends: Option<String>,
    pub fields: Vec<Field>,
    pub bodies: Vec<Body>,
}

pub fn writes(steps: &[Step]) -> bool {
    steps.iter().any(|step| match step {
        Step::Write { .. } => true,
        Step::Branch(then, otherwise) => writes(then) || writes(otherwise),
        Step::Choice(arms) => arms.iter().any(|arm| writes(arm)),
        Step::Loop(body) => writes(body),
        Step::Try { body, handlers, last } => {
            writes(body) || writes(last) || handlers.iter().any(|handler| writes(handler))
        }
        _ => false,
    })
}
