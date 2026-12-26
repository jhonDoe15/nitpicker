//! The values XPath expressions work with.
use super::parse::Lambda;
use std::sync::Arc;

#[derive(Debug)]
pub struct Xml {
    pub name: &'static str,
    pub text: String,
    pub number: Option<i64>,
    pub children: Vec<Arc<Xml>>,
}

pub type Env = Vec<(u32, Bound)>;

/// What a variable is bound to. A `let` value is worked out on first use, as XPath processors do,
/// so a query pays nothing for the variables a file never reaches.
#[derive(Clone)]
pub enum Bound {
    Now(Seq),
    Later(Arc<Later>),
}

pub struct Later {
    pub value: Arc<super::parse::Expr>,
    pub item: Option<Item>,
    pub position: usize,
    pub size: usize,
    /// How many bindings were in scope where the variable was declared.
    pub depth: usize,
    pub done: std::sync::OnceLock<Seq>,
}

pub enum Function {
    Inline(Arc<Lambda>, Env),
    Named(Arc<str>),
}

#[derive(Clone)]
pub enum Item {
    /// The document node above the compilation unit.
    Doc,
    Node(u32),
    Attr(u32, &'static str),
    Text(Arc<str>),
    Flag(bool),
    Whole(i64),
    Real(f64),
    Function(Arc<Function>),
    Map(Arc<Vec<(Item, Seq)>>),
    Array(Arc<Vec<Seq>>),
    Xml(Arc<Xml>),
}

impl Item {
    pub fn is_number(&self) -> bool {
        matches!(self, Item::Whole(_) | Item::Real(_))
    }

    pub fn text(value: &str) -> Item {
        Item::Text(Arc::from(value))
    }

    pub fn is_node(&self) -> bool {
        matches!(self, Item::Doc | Item::Node(_) | Item::Attr(..) | Item::Xml(_))
    }

    /// Where a tree node stands in document order.
    pub fn rank(&self) -> (u32, u8, &'static str) {
        match self {
            Item::Node(id) => (*id + 1, 0, ""),
            Item::Attr(id, key) => (*id + 1, 1, key),
            _ => (0, 0, ""),
        }
    }
}

/// A sequence of items. One item is by far the most common case and needs no allocation.
#[derive(Clone)]
pub enum Seq {
    Empty,
    One(Item),
    Many(Arc<Vec<Item>>),
}

impl Seq {
    pub fn from(mut items: Vec<Item>) -> Seq {
        match items.len() {
            0 => Seq::Empty,
            1 => Seq::One(items.remove(0)),
            _ => Seq::Many(Arc::new(items)),
        }
    }

    /// The same literals with texts of their own.
    pub fn unshared(&self) -> Seq {
        let copy = |item: &Item| match item {
            Item::Text(text) => Item::text(text),
            other => other.clone(),
        };
        Seq::from(self.items().iter().map(copy).collect())
    }

    pub fn items(&self) -> &[Item] {
        match self {
            Seq::Empty => &[],
            Seq::One(item) => std::slice::from_ref(item),
            Seq::Many(items) => items,
        }
    }

    pub fn len(&self) -> usize {
        self.items().len()
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Seq::Empty)
    }

    pub fn into_vec(self) -> Vec<Item> {
        match self {
            Seq::Empty => Vec::new(),
            Seq::One(item) => vec![item],
            Seq::Many(items) => Arc::try_unwrap(items).unwrap_or_else(|shared| (*shared).clone()),
        }
    }

    pub fn flag(value: bool) -> Seq {
        Seq::One(Item::Flag(value))
    }

    pub fn text(value: &str) -> Seq {
        Seq::One(Item::text(value))
    }

    pub fn owned(value: String) -> Seq {
        Seq::shared(Arc::from(value))
    }

    pub fn shared(value: Arc<str>) -> Seq {
        Seq::One(Item::Text(value))
    }

    pub fn whole(value: i64) -> Seq {
        Seq::One(Item::Whole(value))
    }
}

/// A double as XPath writes it.
pub fn real_text(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "INF".to_string()
        } else {
            "-INF".to_string()
        };
    }
    let size = value.abs();
    if size == 0.0 {
        return if value.is_sign_negative() {
            "-0".to_string()
        } else {
            "0".to_string()
        };
    }
    if (1e-6..1e6).contains(&size) {
        return if value.fract() == 0.0 {
            format!("{}", value as i64)
        } else {
            format!("{value}")
        };
    }
    let written = format!("{value:e}");
    let (digits, exponent) = written.split_once('e').unwrap_or((&written, "0"));
    let digits = if digits.contains('.') {
        digits.to_string()
    } else {
        format!("{digits}.0")
    };
    format!("{digits}E{exponent}")
}

impl std::fmt::Debug for Seq {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "sequence of {}", self.len())
    }
}

/// What a parsed query shares by reference count. Cloning a query copies it, so each worker thread evaluates a copy
/// of its own and no two threads count references on the same memory.
pub struct Own<T: ?Sized>(pub std::sync::Arc<T>);

impl Clone for Own<str> {
    fn clone(&self) -> Own<str> {
        Own(Arc::from(&*self.0))
    }
}

impl<T: Clone> Clone for Own<T> {
    fn clone(&self) -> Own<T> {
        Own(Arc::new((*self.0).clone()))
    }
}

impl<T: ?Sized> std::ops::Deref for Own<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: ?Sized> AsRef<T> for Own<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}

impl<T: ?Sized + std::fmt::Debug> std::fmt::Debug for Own<T> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(out)
    }
}

impl<T: ?Sized + std::fmt::Display> std::fmt::Display for Own<T> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(out)
    }
}

impl<T: ?Sized + PartialEq> PartialEq for Own<T> {
    fn eq(&self, other: &Own<T>) -> bool {
        self.0 == other.0
    }
}

/// A sequence of literals written in a query. Cloning it copies their texts.
#[derive(Debug)]
pub struct Literals(pub Seq);

impl Clone for Literals {
    fn clone(&self) -> Literals {
        Literals(self.0.unshared())
    }
}
