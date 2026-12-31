//! What the code holds while it is followed: plain values, and objects that several names may share.
use crate::typescript::stored_secrets::names::may_be_secret;
use crate::typescript::stored_secrets::state::query::Site;
use crate::typescript::syntax::{Class, Function};
use std::sync::Arc;

pub type Id = usize;
pub type Scope = usize;

#[derive(Clone)]
pub struct Closure {
    pub function: Arc<Function>,
    pub module: usize,
    pub scope: Scope,
    pub this: Option<Box<Value>>,
}

#[derive(Clone, PartialEq)]
pub enum Client {
    /// A Prisma client, with the columns it leaves out of every query, by model.
    Prisma(Vec<(String, String)>),
    Repository(String),
}

/// What an answer is written with.
#[derive(Clone, Copy, PartialEq)]
pub enum Responder {
    Express,
    Context,
    Socket,
    Cookies,
}

pub struct Builder {
    pub table: Option<String>,
    pub selection: Option<Value>,
    pub query: String,
}

#[derive(Clone)]
pub enum Schema {
    Object(Vec<String>, bool),
    List(Box<Schema>),
}

#[derive(Clone)]
pub enum Value {
    Unknown,
    /// `null`, `undefined`, or a literal that stands for no secret.
    Empty,
    Text(Arc<str>),
    Flag(bool),
    Ref(Id),
    Union(Arc<Vec<Value>>),
    Function(Arc<Closure>),
    Class(Arc<Class>, usize),
    /// A model or table, by its name.
    Model(String),
    Client(Client),
    Namespace(usize),
    /// Something from a package or a file that is not part of the project: where from, and the names to it.
    Package(Arc<str>, String),
    /// A secret column that was read off the row.
    Secret(String, Id),
    /// Any other field that was read off the row.
    Copied(Id),
    Column(String, String),
    Responder(Responder),
    Request(Id),
    Session,
    Schema(Box<Schema>),
    /// A query of Drizzle that is still being put together.
    Builder(Arc<Builder>),
    /// The callback that receives what `deserializeUser` found.
    Done,
}

impl Value {
    pub fn union(one: Value, other: Value) -> Value {
        let mut all = Vec::new();
        for value in [one, other] {
            match value {
                Value::Union(inner) => all.extend(inner.iter().cloned()),
                Value::Unknown | Value::Empty => {}
                value => all.push(value),
            }
        }
        match all.len() {
            0 => Value::Unknown,
            1 => all.remove(0),
            _ => Value::Union(Arc::new(all.into_iter().take(12).collect())),
        }
    }

    pub fn each(&self) -> Vec<Value> {
        match self {
            Value::Union(all) => all.iter().cloned().collect(),
            value => vec![value.clone()],
        }
    }

    pub fn text(text: &str) -> Value {
        Value::Text(Arc::from(text))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Flavour {
    Plain,
    /// A Mongoose document: `delete` does nothing to it, and its `toJSON` writes it.
    Document,
    /// A Sequelize instance, alike.
    Instance,
    /// An object of an entity class, which `class-transformer` can read.
    Entity,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Library {
    Prisma,
    Drizzle,
    TypeOrm,
    Mongoose,
    Sequelize,
    Sql,
}

#[derive(Clone)]
pub struct Row {
    pub model: String,
    pub library: Library,
    pub flavour: Flavour,
    /// The secret columns that the row holds.
    pub secrets: Vec<String>,
    /// The other columns that are known, which tell whether a plain password signs somebody in.
    pub others: Vec<String>,
    /// Secrets of the row are only known from what the code does with them.
    pub open: bool,
    pub fields: Vec<(String, Value)>,
    pub removed: Vec<String>,
    /// What writes the row leaves these out, and what `@Exclude()` marks.
    pub unwritten: Vec<String>,
    pub excluded: Vec<String>,
    pub failed_delete: bool,
    /// Which query result the row is, kept by its copies.
    pub origin: usize,
    pub query: Option<Site>,
}

impl Row {
    pub fn new(model: &str, library: Library, flavour: Flavour) -> Row {
        Row {
            model: model.to_string(),
            library,
            flavour,
            secrets: Vec::new(),
            others: Vec::new(),
            open: false,
            fields: Vec::new(),
            removed: Vec::new(),
            unwritten: Vec::new(),
            excluded: Vec::new(),
            failed_delete: false,
            origin: 0,
            query: None,
        }
    }

    pub fn remove(&mut self, column: &str) {
        if !self.removed.iter().any(|known| known == column) {
            self.removed.push(column.to_string());
        }
        self.fields.retain(|(name, _)| name != column);
    }

    /// The columns that the code itself names, on a row that no schema declares.
    pub fn name_columns(&mut self, names: Vec<String>) {
        for name in names {
            if may_be_secret(&name) {
                self.add(&name);
            } else {
                self.others.push(name);
            }
        }
    }

    pub fn add(&mut self, column: &str) {
        self.removed.retain(|known| known != column);
        if !self.secrets.iter().any(|known| known == column) {
            self.secrets.push(column.to_string());
        }
    }
}

#[derive(Clone)]
pub enum Object {
    Record {
        fields: Vec<(String, Value)>,
        /// Copies of rows and records that were spread into it.
        spreads: Vec<Value>,
        /// Something that cannot be read was spread into it.
        open: bool,
    },
    Row(Box<Row>),
    List(Value),
    Tuple(Vec<Value>),
    Instance {
        class: Arc<Class>,
        module: usize,
        fields: Vec<(String, Value)>,
    },
}

#[derive(Default)]
pub struct Heap {
    objects: Vec<Object>,
}

impl Heap {
    pub fn add(&mut self, object: Object) -> Value {
        self.objects.push(object);
        Value::Ref(self.objects.len() - 1)
    }

    pub fn get(&self, id: Id) -> &Object {
        &self.objects[id]
    }

    pub fn get_mut(&mut self, id: Id) -> &mut Object {
        &mut self.objects[id]
    }

    pub fn row(&mut self, mut row: Row) -> Value {
        row.origin = self.objects.len();
        self.add(Object::Row(Box::new(row)))
    }

    pub fn list(&mut self, items: Value) -> Value {
        self.add(Object::List(items))
    }

    pub fn record(&mut self, fields: Vec<(String, Value)>) -> Value {
        self.add(Object::Record {
            fields,
            spreads: Vec::new(),
            open: false,
        })
    }
}
