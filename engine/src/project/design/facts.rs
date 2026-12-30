//! What the design rules read: the types of a project, its callables with what they call, read and decide on, and the
//! rows of the rules that need every caller. `docs/internals/shared/facts.md` describes the lists.
use crate::context::calls::callers::repeated::Repeated;
use crate::context::calls::callers::unread::Unread;
use crate::context::calls::needless::Needless;
use crate::context::calls::unused::Unused;
use crate::context::depth::Depth;
use crate::project::facts::Module;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TypeKind {
    Class,
    Data,
    Interface,
    Module,
    Enum,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CallableKind {
    Function,
    Method,
    Constructor,
    Accessor,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Field {
    pub name: String,
    #[serde(default)]
    pub mutable: bool,
    #[serde(default, rename = "private")]
    pub hidden: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Type {
    pub id: String,
    pub file: String,
    pub name: String,
    pub line: usize,
    pub kind: TypeKind,
    pub exported: bool,
    #[serde(default)]
    pub fields: Vec<Field>,
    #[serde(default)]
    pub supertypes: Vec<String>,
    /// All cases of an enum, when they are known.
    pub cases: Option<Vec<String>>,
    /// A framework annotation, a decorator or wiring of its own makes it more than its members.
    #[serde(default)]
    pub adorned: bool,
    #[serde(default)]
    pub published: bool,
    #[serde(default)]
    pub references: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Param {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub variadic: bool,
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub pattern: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Call {
    pub target: String,
    pub line: usize,
    pub receiver: Option<String>,
    /// It runs on every way out.
    #[serde(default)]
    pub cleanup: bool,
    /// The conditionals around it, each with the arm it is in: `<conditional>:<arm>`.
    #[serde(default)]
    pub branch: Vec<String>,
    /// What changes the value the call gives back.
    pub mutation: Option<String>,
    /// Calls with one run directly follow each other, where the language says so itself.
    pub run: Option<String>,
    /// `<list>:<position>` of the statement that is only this call.
    pub statement: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Hop {
    pub target: String,
    pub position: usize,
}

/// How a callable uses one of its parameters.
#[derive(Clone, Debug, Deserialize)]
pub struct ParamUse {
    pub param: usize,
    pub fields: Vec<String>,
    pub forwards: Vec<Hop>,
    /// It is used in a way that hides what is read of it.
    #[serde(default)]
    pub opaque: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Decision {
    /// The id of a type, or `<type id>.<field>`.
    pub subject: String,
    /// The constants each arm covers.
    pub groups: Vec<Vec<String>>,
    pub line: usize,
    /// It picks a value or an action. One that does not answers a yes or no question.
    #[serde(default)]
    pub selects: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Read {
    #[serde(rename = "type")]
    pub of: String,
    /// The fields a condition depends on.
    #[serde(default)]
    pub decided: Vec<String>,
    pub line: usize,
}

/// A body that only calls another callable.
#[derive(Clone, Debug, Deserialize)]
pub struct Forward {
    pub target: String,
    /// The parameter each argument is, -1 for another value.
    pub arguments: Vec<i64>,
    pub returned: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Callable {
    pub id: String,
    pub file: String,
    pub name: String,
    pub line: usize,
    pub kind: CallableKind,
    pub exported: bool,
    #[serde(default)]
    pub packaged: bool,
    pub owner: Option<String>,
    /// A framework or a caller outside the project calls it.
    #[serde(default)]
    pub entry: bool,
    #[serde(default)]
    pub published: bool,
    /// Its body only throws that it is not supported.
    #[serde(default)]
    pub refuses: bool,
    #[serde(default)]
    pub params: Vec<Param>,
    pub returns: Option<String>,
    pub generics: Option<String>,
    pub forward: Option<Forward>,
    #[serde(default)]
    pub calls: Vec<Call>,
    #[serde(default)]
    pub param_uses: Vec<ParamUse>,
    #[serde(default)]
    pub own_fields: Vec<String>,
    pub returns_field: Option<String>,
    #[serde(default)]
    pub decisions: Vec<Decision>,
    #[serde(default)]
    pub reads: Vec<Read>,
    #[serde(default)]
    pub references: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Facts {
    pub modules: Vec<Module>,
    pub types: Vec<Type>,
    pub callables: Vec<Callable>,
    pub depth: Vec<Depth>,
    pub unused: Vec<Unused>,
    pub needless: Vec<Needless>,
    pub steps: Vec<Repeated>,
    pub unread: Vec<Unread>,
}

/// An entry of the policy's `protocols`: what has to be called around the steps of a type.
#[derive(Clone, Debug, Deserialize)]
pub struct Contract {
    #[serde(rename = "type")]
    pub of: String,
    pub open: Vec<String>,
    #[serde(default)]
    pub close: Vec<String>,
    #[serde(default)]
    pub steps: Vec<String>,
}
