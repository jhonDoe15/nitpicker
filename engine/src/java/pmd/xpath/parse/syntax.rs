//! What a parsed expression is made of.
use super::super::quick::names::Name;
use super::super::quick::predicates::Predicates;
use super::super::value::{Literals, Own};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Axis {
    Child,
    Descendant,
    DescendantOrSelf,
    Parent,
    Ancestor,
    AncestorOrSelf,
    FollowingSibling,
    PrecedingSibling,
    Following,
    Preceding,
    Attribute,
    Own,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Test {
    /// `node()`.
    Any,
    /// `*`: an element, or any attribute on the attribute axis.
    Wild,
    Named(Name),
    /// `text()` and the like: nothing in a PMD tree.
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    Same,
    Before,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Math {
    Add,
    Sub,
    Mul,
    Div,
    WholeDiv,
    Rest,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sets {
    Union,
    Intersect,
    Except,
}

#[derive(Debug, Clone)]
pub enum Key {
    Name(Own<str>),
    Whole(i64),
    All,
    Computed(Box<Expr>),
}

#[derive(Debug, Clone)]
pub struct Lambda {
    pub parameters: Vec<u32>,
    pub body: Expr,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Sequence(Vec<Expr>),
    /// A sequence of literals, built once.
    Fixed(Literals),
    Whole(i64),
    Real(f64),
    Text(Own<str>),
    Variable(u32),
    Context,
    Root,
    Path(Box<Expr>, Box<Expr>),
    Step(Axis, Test, Predicates),
    Filter(Box<Expr>, Box<Expr>),
    Call(Own<str>, Vec<Expr>),
    Dynamic(Box<Expr>, Vec<Expr>),
    Inline(Own<Lambda>),
    Reference(Own<str>, usize),
    Map(Vec<(Expr, Expr)>),
    Array(Vec<Expr>),
    Lookup(Box<Expr>, Key),
    OwnLookup(Key),
    For(u32, Box<Expr>, Box<Expr>),
    /// The flag is on when the value is worked out on first use instead of at the declaration.
    Let(u32, Own<Expr>, Box<Expr>, bool),
    Quantified(bool, u32, Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    General(Cmp, Box<Expr>, Box<Expr>),
    Single(Cmp, Box<Expr>, Box<Expr>),
    Nodes(Order, Box<Expr>, Box<Expr>),
    Concat(Box<Expr>, Box<Expr>),
    Range(Box<Expr>, Box<Expr>),
    Math(Math, Box<Expr>, Box<Expr>),
    Negate(Box<Expr>),
    Sets(Sets, Box<Expr>, Box<Expr>),
    Each(Box<Expr>, Box<Expr>),
}

impl Key {
    fn part(&self) -> Option<&Expr> {
        match self {
            Key::Computed(inner) => Some(inner),
            _ => None,
        }
    }
}

impl Expr {
    /// The expressions directly inside this one, in the order they are written.
    pub fn parts(&self) -> Vec<&Expr> {
        match self {
            Expr::Whole(_) | Expr::Real(_) | Expr::Text(_) | Expr::Fixed(_) => Vec::new(),
            Expr::Variable(_) | Expr::Context | Expr::Root | Expr::Reference(..) => Vec::new(),
            Expr::Sequence(parts) | Expr::Array(parts) | Expr::Call(_, parts) => parts.iter().collect(),
            Expr::Step(_, _, predicates) => predicates.iter().collect(),
            Expr::Dynamic(function, arguments) => std::iter::once(&**function).chain(arguments).collect(),
            Expr::Inline(lambda) => vec![&lambda.body],
            Expr::Map(entries) => entries.iter().flat_map(|(key, value)| [key, value]).collect(),
            Expr::Lookup(base, key) => std::iter::once(&**base).chain(key.part()).collect(),
            Expr::OwnLookup(key) => key.part().into_iter().collect(),
            Expr::Let(_, value, body, _) => vec![value, body],
            Expr::If(condition, then, otherwise) => vec![condition, then, otherwise],
            Expr::Negate(inner) => vec![inner],
            Expr::Path(left, right)
            | Expr::Filter(left, right)
            | Expr::Each(left, right)
            | Expr::For(_, left, right)
            | Expr::Quantified(_, _, left, right)
            | Expr::Or(left, right)
            | Expr::And(left, right)
            | Expr::General(_, left, right)
            | Expr::Single(_, left, right)
            | Expr::Nodes(_, left, right)
            | Expr::Concat(left, right)
            | Expr::Range(left, right)
            | Expr::Math(_, left, right)
            | Expr::Sets(_, left, right) => vec![left, right],
        }
    }
}
