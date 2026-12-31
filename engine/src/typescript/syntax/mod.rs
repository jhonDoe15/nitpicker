//! An owned, small syntax tree of a module, for the checks that follow values across files.
mod declarations;
mod expressions;
mod markup;
mod statements;

use std::sync::Arc;

pub use declarations::module;
pub use expressions::key_name;

#[derive(Clone)]
pub struct Node {
    pub at: u32,
    pub kind: Kind,
}

impl Node {
    /// The last name of `a.b.c`.
    pub fn last_name(&self) -> &str {
        match &self.kind {
            Kind::Name(name) | Kind::Member(_, name) => name,
            _ => "",
        }
    }

    /// The first name of `a.b().c`.
    pub fn root(&self) -> &str {
        match &self.kind {
            Kind::Name(name) => name,
            Kind::Member(object, _) | Kind::Call(object, _) => object.root(),
            _ => "",
        }
    }
}

#[derive(Clone)]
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
    Null,
    Template(Vec<String>, Vec<Node>),
    Tagged(Box<Node>, Vec<String>, Vec<Node>),
    Object(Vec<Entry>),
    Array(Vec<Node>),
    Spread(Box<Node>),
    Binary(&'static str, Box<Node>, Box<Node>),
    Logical(Box<Node>, Box<Node>),
    Choice(Box<Node>, Box<Node>, Box<Node>),
    Negated(Box<Node>),
    Delete(Box<Node>),
    Element(Box<Element>),
    Await(Box<Node>),
    Function(Arc<Function>),
    Assign(Box<Node>, &'static str, Box<Node>),
    Step(Box<Node>, &'static str),
    Many(Vec<Node>),
    Unknown,
}

#[derive(Clone)]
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
    /// Declared with `'use server'` as its first statement.
    pub is_action: bool,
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
    pub decorators: Vec<Node>,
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

/// A piece of markup: the tag, what it is given by name, and what stands inside it.
#[derive(Clone)]
pub struct Element {
    pub tag: Option<String>,
    pub attributes: Vec<(Option<String>, Node)>,
    pub children: Vec<Node>,
}
