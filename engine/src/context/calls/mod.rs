pub mod callers;
pub mod command;
mod constant;
pub mod needless;
pub mod skipped_check;
pub mod unused;

pub use constant::Constant;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Argument {
    Constant { value: Constant },
    Derived { from: usize, path: Vec<String> },
    Spread,
    Opaque,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Use {
    Returned,
    Field {
        name: String,
    },
    Method {
        name: String,
        constants: Vec<Option<Constant>>,
    },
    Default {
        operator: String,
        value: Option<Constant>,
    },
    Check {
        against: Option<Constant>,
    },
    Passed {
        into: String,
        file: Option<String>,
        position: usize,
        others: Vec<Option<Constant>>,
    },
    Opaque,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catch {
    pub only: bool,
    pub substitute: Option<Constant>,
    pub rethrows: bool,
    pub other: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Call {
    pub file: String,
    pub line: usize,
    pub caller: String,
    pub test: bool,
    pub args: Vec<Argument>,
    pub uses: Vec<Use>,
    pub catch: Option<Catch>,
    pub awaited: bool,
    /// Whether a use of the result may run at another time than the call, not run after it, or also take another
    /// value.
    #[serde(skip)]
    pub apart: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Parameter {
    pub name: String,
    pub optional: bool,
    pub rest: bool,
    /// Whether the body branches on the value.
    #[serde(skip)]
    pub tested: bool,
    /// Whether it takes an object of options.
    #[serde(skip)]
    pub bag: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReturnType {
    pub text: String,
    pub named: bool,
    pub shared: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Function {
    pub file: String,
    pub line: usize,
    pub name: String,
    pub exported: bool,
    pub params: Vec<Parameter>,
    pub return_type: Option<ReturnType>,
    pub asynchronous: bool,
    pub incomplete: Option<String>,
    pub calls: Vec<Call>,
    /// The value of its own the function builds for its callers, if it does.
    #[serde(skip)]
    pub result: Option<Built>,
    /// Whether a type stated for the value that holds the function fixes its parameters.
    #[serde(skip)]
    pub shaped: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Built {
    /// The member of the value that reports a failure, such as `error`.
    pub failure: Option<String>,
    /// The fields of the object, when every returned value is an object written out with the same ones and no type
    /// is stated for it.
    pub keys: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct LibraryCall {
    pub package: String,
    pub member: String,
    pub constructs: bool,
    #[serde(flatten)]
    pub call: Call,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Facts {
    pub functions: Vec<Function>,
    pub library: Vec<LibraryCall>,
}
