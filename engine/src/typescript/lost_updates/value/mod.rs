//! What the code holds while it runs: clients, tables, rows and the numbers taken from them.
pub mod rows;

use super::project::databases::Database;
use crate::typescript::syntax::{Class, Function};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Library {
    Prisma,
    Drizzle,
    Knex,
    Kysely,
    TypeOrm,
    Sequelize,
    Mikro,
    Mongoose,
    Mongo,
    Supabase,
    Firestore,
    Sql,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Level {
    #[default]
    Default,
    ReadCommitted,
    Repeatable,
    Serializable,
    /// Set somewhere the code does not show.
    Unseen,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Client {
    pub library: Library,
    pub database: Database,
    pub tx: Option<usize>,
    pub level: Level,
    /// Which connection this is, for drivers that begin and commit by statement.
    pub id: usize,
    /// A connection pool, whose statements may each take another connection.
    pub pooled: bool,
    /// Every model of this connection counts and compares a version.
    pub versioned: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Version {
    #[default]
    None,
    TypeOrm,
    Sequelize,
    Mikro,
    MongooseCompared,
    MongooseList,
}

#[derive(Default, Debug)]
pub struct Table {
    pub name: String,
    pub version: Version,
    /// The class that declares the entity, for its methods.
    pub class: Option<(usize, usize)>,
}

#[derive(Debug)]
pub struct Old {
    pub row: usize,
    pub column: String,
    /// How the code names the number.
    pub shown: String,
    pub summed: bool,
    pub down: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Derived {
    pub parts: Vec<Rc<Old>>,
    /// Where the finding stands, and whether a later place may replace it.
    pub place: Option<(usize, u32, bool)>,
    pub clamped: bool,
    pub averaged: bool,
}

pub struct Closure {
    pub file: usize,
    pub function: Arc<Function>,
    pub scopes: Vec<HashMap<String, Value>>,
    pub this: Value,
}

#[derive(Clone, Default)]
pub enum Value {
    #[default]
    Unknown,
    /// Something a caller or a request gives, told apart by its path.
    Input(Rc<str>),
    Text(Rc<str>),
    Number(f64),
    Bool(bool),
    Package(Rc<str>, Rc<str>),
    Client(Rc<Client>),
    /// A table, model or repository of a client.
    Handle(Rc<Client>, Rc<Table>),
    Table(Rc<Table>),
    Row(usize),
    Rows(usize),
    Field(usize, Rc<str>, Rc<str>),
    Derived(Rc<Derived>),
    Object(Rc<Vec<Item>>),
    List(Rc<Vec<Value>>),
    Function(Rc<Closure>),
    Class(usize, Arc<Class>),
    Instance(usize, Arc<Class>),
    Builder(Rc<Builder>),
    /// A column of a table, as builders name it.
    Column(Rc<str>),
    /// A condition of a builder: column equals value.
    Equals(Rc<str>, Box<Value>),
    /// SQL text with the values put into it.
    Sql(Rc<str>, Rc<Vec<Value>>),
    /// A Firestore document.
    Document(Rc<Client>, Rc<Vec<Value>>),
}

#[derive(Clone)]
pub struct Item {
    pub key: Rc<str>,
    pub value: Value,
    pub at: u32,
}

pub struct Segment {
    pub name: String,
    pub arguments: Vec<Value>,
}

pub struct Builder {
    pub client: Rc<Client>,
    pub table: Rc<Table>,
    pub segments: Vec<Rc<Segment>>,
    pub file: usize,
    pub at: u32,
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(items) => items
                .iter()
                .rev()
                .find(|item| &*item.key == key)
                .map(|item| &item.value),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn is_true(&self) -> bool {
        matches!(self, Value::Bool(true))
    }

    pub fn object(items: Vec<(&str, Value)>) -> Value {
        let items = items.into_iter().map(|(key, value)| Item {
            key: key.into(),
            value,
            at: 0,
        });
        Value::Object(Rc::new(items.collect()))
    }

    /// Whether two values surely are the same at run time.
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Input(left), Value::Input(right)) | (Value::Text(left), Value::Text(right)) => left == right,
            (Value::Number(left), Value::Number(right)) => left == right,
            (Value::Bool(left), Value::Bool(right)) => left == right,
            (Value::Field(row, column, _), Value::Field(other, named, _)) => row == other && column == named,
            (Value::Document(_, left), Value::Document(_, right)) => {
                left.len() == right.len() && left.iter().zip(right.iter()).all(|(left, right)| left.same(right))
            }
            _ => false,
        }
    }
}
