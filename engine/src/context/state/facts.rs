use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OwnerKind {
    Class,
    Enum,
    Record,
    Struct,
    Component,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Open {
    Visible,
    Annotated,
    Serialized,
    Reflective,
    UnknownReceiver,
    NeverWritten,
    Borrowed,
    PassedOn,
    ChildModule,
    Unrecognised,
    TooManyPaths,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case", tag = "origin", content = "name")]
pub enum Origin {
    Field(String),
    Name(String),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case", tag = "as", content = "of")]
pub enum How {
    Same,
    Copy,
    Member(String),
    Length,
    Empty,
    Compare(String),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case", tag = "class")]
pub enum Value {
    True,
    False,
    Null,
    Literal { text: String },
    Constant { text: String },
    Present,
    Default,
    Derived { from: Origin, how: How },
    Call { name: String, arguments: Vec<Value> },
    Changed { by: String },
    Source { text: String },
    Opaque,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Check {
    pub subject: Value,
    pub operator: String,
    pub other: Option<Value>,
}

impl Value {
    pub fn is_known(&self) -> bool {
        matches!(self, Value::Null | Value::Literal { .. } | Value::Constant { .. })
    }

    /// The value, or the source text on one line when nothing is known about it.
    pub fn or_written(self, source: &str) -> Value {
        match self {
            Value::Opaque | Value::Present => Value::Source {
                text: source.split_whitespace().collect::<Vec<_>>().join(" "),
            },
            known => known,
        }
    }

    pub fn mentions(&self, name: &str) -> bool {
        let word = |c: char| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '#');
        match self {
            Value::Derived {
                from: Origin::Field(from) | Origin::Name(from),
                ..
            } => from == name,
            Value::Call { arguments, .. } => arguments.iter().any(|argument| argument.mentions(name)),
            Value::Source { text } | Value::Constant { text } => text.split(word).any(|part| part == name),
            _ => false,
        }
    }
}

impl Check {
    pub fn mentions(&self, name: &str) -> bool {
        self.subject.mentions(name) || self.other.as_ref().is_some_and(|other| other.mentions(name))
    }

    pub fn of(subject: Value, operator: impl Into<String>, other: Option<Value>) -> Vec<Check> {
        vec![Check {
            subject,
            operator: operator.into(),
            other,
        }]
    }
}

pub fn opposite(operator: &str) -> Option<(&'static str, &'static str)> {
    let pairs = [
        ("==", "!="),
        ("<", ">="),
        (">", "<="),
        ("<=", ">"),
        (">=", "<"),
        ("!=", "=="),
    ];
    pairs.into_iter().find(|(known, _)| *known == operator)
}

#[derive(Clone, Debug, Serialize)]
pub struct Field {
    pub name: String,
    pub line: usize,
    #[serde(rename = "type")]
    pub declared: String,
    pub initial: Option<Value>,
    pub open: Option<Open>,
    pub shared: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Write {
    pub field: String,
    pub method: usize,
    pub line: usize,
    pub value: Value,
    pub other_instance: bool,
    pub checks: Vec<Check>,
    pub later_checks: Vec<Check>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Leave {
    Return,
    Throw,
    Suspend,
    Call,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Group {
    pub leave: Leave,
    pub writes: Vec<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Read {
    pub field: String,
    pub before_write: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Method {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub line: usize,
    pub construction: bool,
    pub deferred: bool,
    pub parameters: usize,
    pub always_throws: bool,
    pub reads: Vec<Read>,
    pub calls: Vec<String>,
    pub groups: Vec<Group>,
    #[serde(skip)]
    pub stored_on_return: BTreeSet<String>,
    #[serde(skip)]
    pub plain: Vec<String>,
    #[serde(skip)]
    pub tested: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Owner {
    pub name: String,
    pub kind: OwnerKind,
    pub line: usize,
    pub extends: Option<String>,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
    pub writes: Vec<Write>,
}

#[derive(Clone, Debug)]
pub enum Step {
    Write {
        field: String,
        line: usize,
        value: Value,
        other_instance: bool,
    },
    Read(String),
    Call {
        own: Option<String>,
        may_throw: bool,
    },
    Suspend,
    Forget(String),
    Assume(Vec<Check>),
    Branch(Vec<Step>, Vec<Step>),
    Choice(Vec<Vec<Step>>),
    Loop(Vec<Step>),
    Try {
        body: Vec<Step>,
        handlers: Vec<Vec<Step>>,
        last: Vec<Step>,
    },
    Return,
    Throw,
    Break,
    Continue,
}

#[derive(Clone, Debug, Default)]
pub struct Body {
    pub name: String,
    pub file: Option<String>,
    pub line: usize,
    pub construction: bool,
    pub deferred: bool,
    pub parameters: usize,
    pub plain: Vec<String>,
    pub tested: Vec<String>,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug)]
pub struct Declared {
    pub name: String,
    pub kind: OwnerKind,
    pub line: usize,
    pub extends: Option<String>,
    pub fields: Vec<Field>,
    pub bodies: Vec<Body>,
}

pub fn each(steps: &[Step], visit: &mut dyn FnMut(&Step)) {
    for step in steps {
        visit(step);
        match step {
            Step::Branch(then, otherwise) => {
                each(then, visit);
                each(otherwise, visit);
            }
            Step::Choice(arms) => arms.iter().for_each(|arm| each(arm, visit)),
            Step::Loop(body) => each(body, visit),
            Step::Try { body, handlers, last } => {
                each(body, visit);
                for handler in handlers {
                    each(handler, visit);
                }
                each(last, visit);
            }
            _ => {}
        }
    }
}

pub fn writes(steps: &[Step]) -> bool {
    let mut found = false;
    each(steps, &mut |step| found |= matches!(step, Step::Write { .. }));
    found
}
