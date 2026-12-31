mod declarations;
mod expressions;
mod statements;

use std::sync::Arc;

pub use declarations::module;

pub struct Node {
    pub at: u32,
    pub kind: Kind,
}

pub enum Kind {
    Name(String),
    This,
    Member(Box<Node>, String),
    Index(Box<Node>, Box<Node>),
    Call(Box<Node>, Vec<Node>),
    New(Box<Node>, Vec<Node>),
    Number(f64),
    Text(String),
    Bool(bool),
    Template(Vec<String>, Vec<Node>),
    Tagged(Box<Node>, Vec<String>, Vec<Node>),
    Object(Vec<Entry>),
    Array(Vec<Node>),
    Spread(Box<Node>),
    Binary(&'static str, Box<Node>, Box<Node>),
    Logical(Box<Node>, Box<Node>),
    Choice(Box<Node>, Box<Node>, Box<Node>),
    Negated(Box<Node>),
    Await(Box<Node>),
    Function(Arc<Function>),
    Assign(Box<Node>, &'static str, Box<Node>),
    Step(Box<Node>, &'static str),
    Many(Vec<Node>),
    Unknown,
}

pub struct Entry {
    pub at: u32,
    pub key: Option<String>,
    pub value: Node,
}

pub enum Pattern {
    Name(String),
    Object(Vec<(String, Pattern)>, Option<String>),
    Array(Vec<Option<Pattern>>),
}

pub enum Stmt {
    Let(Pattern, Option<Node>),
    Expr(Node),
    Return(Option<Node>),
    If(Node, Vec<Stmt>, Vec<Stmt>),
    Block(Vec<Stmt>),
    Loop(Option<Pattern>, Option<Node>, Vec<Stmt>),
    Function(String, Arc<Function>),
    Class(Arc<Class>),
}

#[derive(Default, Clone)]
pub struct TypeName {
    pub name: String,
    pub argument: Option<String>,
}

pub struct Param {
    pub pattern: Pattern,
    pub of: TypeName,
    pub decorators: Vec<Node>,
    pub is_property: bool,
}

pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub body: Vec<Stmt>,
    pub decorators: Vec<Node>,
}

pub struct Property {
    pub name: String,
    pub of: TypeName,
    pub decorators: Vec<Node>,
    pub value: Option<Node>,
}

pub struct Class {
    pub name: String,
    pub parent: Option<String>,
    pub properties: Vec<Property>,
    pub methods: Vec<Arc<Function>>,
}

pub struct Import {
    pub local: String,
    pub source: String,
    /// None for the whole module.
    pub name: Option<String>,
}

#[derive(Default)]
pub struct Module {
    pub imports: Vec<Import>,
    pub body: Vec<Stmt>,
    /// Exported name, local name.
    pub exports: Vec<(String, String)>,
    /// Exported name (none for `*`), imported name, source.
    pub re_exports: Vec<(Option<String>, Option<String>, String)>,
}
