//! What an expression of the project may stand for, as far as the rule needs to know it.
pub mod syntax;

use oxc_semantic::NodeId;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// A node of one file of the project.
pub type At = (usize, NodeId);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Library {
    Mongoose,
    Sequelize,
}

/// Which fields a query leaves in a row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub only: Option<BTreeSet<String>>,
    pub without: BTreeSet<String>,
    pub with: BTreeSet<String>,
    pub unsure: bool,
    /// `unscoped()` leaves the default scope out.
    pub unscoped: bool,
}

/// A row of a model, or a nested object, subdocument or map inside one.
#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub model: usize,
    pub path: Vec<String>,
    pub selection: Selection,
    pub populated: BTreeMap<String, Selection>,
    /// It was made by the code, so it may hold what a loose schema was handed.
    pub made: bool,
}

impl Doc {
    pub fn of(model: usize) -> Doc {
        Doc {
            model,
            path: Vec::new(),
            selection: Selection::default(),
            populated: BTreeMap::new(),
            made: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Query {
    pub doc: Doc,
    pub many: bool,
    /// The rows come out as plain objects.
    pub lean: bool,
    /// The code does not show what the query gives.
    pub broken: bool,
}

impl Query {
    pub fn result(&self) -> Value {
        if self.broken {
            return Value::Unknown;
        }
        let row = if self.lean {
            Value::Plain
        } else {
            Value::Doc(Rc::new(self.doc.clone()))
        };
        if self.many { Value::List(Rc::new(row)) } else { row }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `null`, `undefined` or nothing yet: it says nothing about the others.
    Nothing,
    Unknown,
    Plain,
    /// A library or something exported by it, such as `mongoose` or its `Schema`.
    Imported(Library, Rc<str>),
    Connection {
        raw: bool,
    },
    Schema(At),
    Model {
        model: usize,
        selection: Selection,
    },
    Doc(Rc<Doc>),
    List(Rc<Value>),
    Tuple(Rc<Vec<Value>>),
    /// An object literal of the project.
    Object(At),
    Record(Rc<BTreeMap<String, Value>>),
    Module(usize),
    Function(At),
    Class(At),
    Instance(At),
    Query(Rc<Query>),
}

impl Value {
    pub fn doc(doc: Doc) -> Value {
        Value::Doc(Rc::new(doc))
    }

    pub fn list(element: Value) -> Value {
        Value::List(Rc::new(element))
    }

    pub fn record<const N: usize>(entries: [(&str, Value); N]) -> Value {
        let entries = entries.into_iter().map(|(name, value)| (name.to_string(), value));
        Value::Record(Rc::new(entries.collect()))
    }

    /// What a place holds that may hold either.
    pub fn join(self, other: Value) -> Value {
        match (self, other) {
            (Value::Nothing, value) | (value, Value::Nothing) => value,
            (Value::Doc(left), Value::Doc(right)) if left.model == right.model && left.path == right.path => {
                let mut doc = (*left).clone();
                doc.made |= right.made;
                doc.selection.unsure |= right.selection != left.selection;
                doc.populated.retain(|name, _| right.populated.contains_key(name));
                Value::doc(doc)
            }
            (Value::List(left), Value::List(right)) => Value::list((*left).clone().join((*right).clone())),
            (left, right) if left == right => left,
            _ => Value::Unknown,
        }
    }

    pub fn awaited(self) -> Value {
        match self {
            Value::Query(query) => query.result(),
            value => value,
        }
    }

    pub fn element(self) -> Value {
        match self.awaited() {
            Value::List(element) => (*element).clone(),
            Value::Tuple(values) => values
                .iter()
                .cloned()
                .map(Value::awaited)
                .fold(Value::Nothing, Value::join),
            _ => Value::Unknown,
        }
    }

    pub fn item(self, index: usize) -> Value {
        match self.awaited() {
            Value::Tuple(values) => values.get(index).cloned().map_or(Value::Unknown, Value::awaited),
            value => value.element(),
        }
    }
}
