//! The code of one module in a small form of its own: only what decides which values a loop reads and writes. It owns
//! its parts, so a function of another file can be read without keeping that file's syntax tree.
mod lower;
mod members;
pub mod types;
mod walk;

pub use lower::module;
use members::Members;
use std::collections::HashMap;
use std::sync::OnceLock;
use types::{Declared, Type};

pub type Id = usize;
pub type Symbol = usize;
pub type FunctionId = usize;

#[derive(Debug)]
pub struct Node {
    pub kind: Kind,
    pub start: u32,
    pub end: u32,
    pub parent: Id,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Text(String),
    Number(f64),
    Flag(bool),
    Null,
    /// A regular expression. With the flag `g` or `y` it remembers where it stopped.
    Pattern {
        remembers: bool,
    },
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Same,
    Different,
    Less,
    More,
    In,
    Math,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joint {
    And,
    Or,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Set,
    Compute,
    Keep(Joint),
}

#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub value: Id,
    pub spread: bool,
}

#[derive(Debug)]
pub enum Key {
    Name(String),
    Computed(Id),
    Spread,
}

#[derive(Debug, Clone, Copy)]
pub enum Turns {
    Of {
        list: Id,
        waits: bool,
    },
    In {
        object: Id,
    },
    Test {
        start: Option<Id>,
        test: Option<Id>,
        step: Option<Id>,
    },
}

#[derive(Debug)]
pub enum Kind {
    List(Vec<Id>),
    Declare {
        init: Option<Id>,
        defaults: Vec<Id>,
    },
    Return(Option<Id>),
    Throw(Id),
    If {
        test: Id,
        yes: Id,
        no: Option<Id>,
    },
    Loop {
        turns: Turns,
        body: Id,
    },
    Switch {
        on: Id,
        cases: Vec<(Option<Id>, Id)>,
    },
    Try {
        body: Id,
        catch: Option<Id>,
        last: Option<Id>,
    },
    Leave {
        again: bool,
        label: Option<String>,
    },
    Labeled {
        label: String,
        body: Id,
    },
    Nothing,
    Literal(Literal),
    Name(Symbol),
    Global(String),
    This,
    Member {
        object: Id,
        name: String,
    },
    Index {
        object: Id,
        key: Id,
    },
    Call {
        callee: Id,
        given: Vec<Item>,
        makes: bool,
    },
    Object(Vec<(Key, Id)>),
    Array(Vec<Item>),
    Template(Vec<Id>),
    Binary {
        operator: Operator,
        left: Id,
        right: Id,
    },
    Logic {
        joint: Joint,
        left: Id,
        right: Id,
    },
    Not(Id),
    Unary(Id),
    Choice {
        test: Id,
        yes: Id,
        no: Id,
    },
    Assign {
        target: Id,
        value: Id,
        how: How,
    },
    /// The targets that a destructuring assignment writes to.
    Targets(Vec<Id>),
    Step(Id),
    Delete(Id),
    Function(FunctionId),
    Class(usize),
    Await(Id),
    Yield(Option<Id>),
    Sequence(Vec<Id>),
    Element {
        attributes: Vec<(String, Id)>,
        children: Vec<Id>,
    },
    /// Code that is not followed, such as a tagged template.
    Unread(Vec<Id>),
}

#[derive(Debug)]
pub struct Parameter {
    pub default: Option<Id>,
    pub written: Option<Type>,
    pub rest: bool,
}

#[derive(Debug)]
pub struct Function {
    pub node: Id,
    pub name: Option<String>,
    pub parameters: Vec<Parameter>,
    /// What stands in for missing parts of its parameters.
    pub defaults: Vec<Id>,
    pub body: Id,
    pub is_expression: bool,
    pub waits: bool,
    pub yields: bool,
    pub is_arrow: bool,
    pub returns: Option<Type>,
    pub class: Option<usize>,
}

impl Function {
    /// Whether a call hands back a promise or an iterator instead of what the body returns.
    pub fn is_suspended(&self) -> bool {
        self.waits || self.yields
    }
}

#[derive(Debug)]
pub struct Field {
    pub name: String,
    pub value: Option<Id>,
    pub is_private: bool,
    pub written: Option<Type>,
}

#[derive(Debug, Default)]
pub struct Class {
    pub node: Id,
    pub fields: Vec<Field>,
    pub methods: Vec<(String, FunctionId)>,
    /// Getters and setters.
    pub accessors: Vec<(String, FunctionId)>,
    pub constructor: Option<FunctionId>,
    pub extends: bool,
    /// The class of the same module that it extends.
    pub base: Option<Symbol>,
}

#[derive(Debug, Clone)]
pub enum Part {
    Named(String),
    Item(usize),
    Rest,
}

#[derive(Debug, Clone, Copy)]
pub enum From {
    Value(Id),
    Element(Id),
    Key(Id),
    Parameter(FunctionId, usize),
    Unknown,
}

/// Where a variable gets a value: the value and the part of it that a pattern takes.
#[derive(Debug, Clone)]
pub struct Source {
    pub from: From,
    pub path: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Role {
    Variable,
    Function(FunctionId),
    Class(usize),
    Import(String, Option<String>),
    Enum,
}

#[derive(Debug)]
pub struct Named {
    pub name: String,
    pub role: Role,
    pub sources: Vec<Source>,
    pub uses: Vec<Id>,
    /// Where it gets another value after it was declared.
    pub assigned: Vec<Id>,
    pub written: Option<Type>,
    pub start: u32,
    pub is_top: bool,
}

#[derive(Debug, Clone)]
pub enum Export {
    Symbol(Symbol),
    Value(Id),
    From(String, Option<String>),
}

#[derive(Debug, Default)]
pub struct Module {
    pub path: String,
    pub root: Id,
    pub nodes: Vec<Node>,
    pub symbols: Vec<Named>,
    pub functions: Vec<Function>,
    pub classes: Vec<Class>,
    pub types: HashMap<String, Declared>,
    pub imports: HashMap<String, (String, Option<String>)>,
    pub exports: HashMap<String, Export>,
    pub stars: Vec<String>,
    members: OnceLock<Members>,
}
