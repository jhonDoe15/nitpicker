use serde::Serialize;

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
    ChangedByMethod,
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
    pub line: usize,
    pub construction: bool,
    pub deferred: bool,
    pub parameters: usize,
    pub always_throws: bool,
    pub reads: Vec<Read>,
    pub calls: Vec<String>,
    pub groups: Vec<Group>,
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
    pub kind: OwnerKind,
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
