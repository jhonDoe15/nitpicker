mod exports;
mod expression;
mod lower;
mod modules;
mod symbols;

pub use lower::lower;
pub use modules::{At, Env, Modules};

#[derive(Clone, Default)]
pub enum Expr {
    Str(String),
    Join(Vec<Expr>),
    Global(String),
    Var(usize),
    Param(usize, usize),
    Rest(usize, usize),
    Import(String, String),
    Member(Box<Expr>, String),
    Call(Box<Expr>, Vec<Expr>),
    New(Box<Expr>, Vec<Expr>),
    Choice(Box<Choice>),
    Either(Box<Expr>, Box<Expr>),
    Object(Vec<Prop>),
    Array(Vec<Expr>),
    Spread(Box<Expr>),
    Function(usize),
    Nothing,
    #[default]
    Unknown,
}

#[derive(Clone)]
pub struct Choice {
    pub test: String,
    pub is_negated: bool,
    pub tested: Expr,
    pub asks_absence: bool,
    pub then: Expr,
    pub otherwise: Expr,
}

#[derive(Clone)]
pub enum Prop {
    Pair(String, Expr),
    Spread(Expr),
    Computed,
}

#[derive(Default)]
pub struct Binding {
    pub name: String,
    pub value: Expr,
    pub is_changed: bool,
}

#[derive(Default)]
pub struct Function {
    pub params: Vec<(String, Option<Expr>)>,
    pub returns: Vec<Expr>,
    pub changes_requests: bool,
}

pub struct Call {
    pub callee: Expr,
    pub args: Vec<Expr>,
    pub is_new: bool,
    pub within: Vec<usize>,
    pub place: (usize, usize),
}

#[derive(Default)]
pub struct Module {
    pub path: std::path::PathBuf,
    pub bindings: Vec<Binding>,
    pub functions: Vec<Function>,
    pub calls: Vec<Call>,
    pub exports: Vec<(String, Expr)>,
    pub stars: Vec<String>,
    pub writes: Vec<(Expr, String, Expr)>,
    pub imports: Vec<String>,
    pub strings: Vec<String>,
    pub is_common_js: bool,
}
