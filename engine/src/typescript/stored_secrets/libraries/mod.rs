//! What the database libraries give back.
pub mod data;
pub mod drizzle;
pub mod mongoose;
pub mod orm;
pub mod prisma;

use super::eval::{Frame, Machine};
use super::models::Model;
use super::value::{Flavour, Library, Object, Row, Value};
use crate::typescript::syntax::{Kind, Node};

/// The columns a query asks for.
#[derive(Default, Clone)]
pub struct Selection {
    /// Only these, when the query names what it wants.
    pub only: Option<Vec<String>>,
    pub omit: Vec<String>,
    /// Hidden columns that the query asks for.
    pub added: Vec<String>,
    pub relations: Vec<(String, Selection)>,
}

impl Selection {
    fn takes(&self, column: &str, hidden: bool) -> bool {
        let named = |list: &[String]| list.iter().any(|name| name == column);
        match &self.only {
            Some(only) => named(only),
            None => !named(&self.omit) && (!hidden || named(&self.added)),
        }
    }
}

/// How a query is written, such as `prisma.user.findMany`.
pub fn written(node: &Node) -> String {
    match &node.kind {
        Kind::Name(name) => name.clone(),
        Kind::This => "this".to_string(),
        Kind::Member(object, name) => format!("{}.{name}", written(object)),
        Kind::Call(callee, _) => format!("{}()", written(callee)),
        _ => String::new(),
    }
}

pub fn capitalized(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

impl Machine<'_> {
    /// A row of a model as a query with `selection` gives it.
    pub fn fetch(&mut self, model: &Model, selection: &Selection, query: &str, module: usize, depth: usize) -> Value {
        let flavour = match model.library {
            Library::Mongoose => Flavour::Document,
            Library::Sequelize => Flavour::Instance,
            Library::TypeOrm => Flavour::Entity,
            _ => Flavour::Plain,
        };
        let mut row = Row::new(&model.name, model.library, flavour);
        row.query = Some((query.to_string(), module));
        row.unwritten.clone_from(&model.unwritten);
        let secrets: Vec<&str> = model.secrets().into_iter().map(|column| column.name.as_str()).collect();
        for column in &model.columns {
            if !selection.takes(&column.name, column.hidden) {
                continue;
            }
            if secrets.contains(&column.name.as_str()) && !model.opaque {
                row.secrets.push(column.name.clone());
            } else {
                row.others.push(column.name.clone());
            }
            if column.excluded {
                row.excluded.push(column.name.clone());
            }
        }
        for (field, inner) in &selection.relations {
            let Some(relation) = model.relation(field).filter(|_| depth < 3) else {
                continue;
            };
            let Some(target) = self.models.find(model.library, &relation.target).cloned() else {
                continue;
            };
            let value = self.fetch(&target, inner, query, module, depth + 1);
            let value = if relation.many { self.heap.list(value) } else { value };
            row.fields.push((field.clone(), value));
        }
        self.heap.row(row)
    }

    /// A row of a model that no schema of the project declares: its columns show in what the code does with it.
    pub fn unknown_row(&mut self, name: &str, library: Library, query: &str, module: usize) -> Value {
        let mut row = Row::new(&capitalized(name), library, Flavour::Plain);
        row.open = true;
        row.query = Some((query.to_string(), module));
        self.heap.row(row)
    }

    /// The fields of an object, unless something that cannot be read is in it.
    pub fn entries(&self, value: &Value) -> Option<Vec<(String, Value)>> {
        let Value::Ref(id) = value else {
            return None;
        };
        match self.heap.get(*id) {
            Object::Record {
                fields,
                open: false,
                spreads,
            } if spreads.is_empty() => Some(fields.clone()),
            _ => None,
        }
    }

    pub fn entry(&self, value: &Value, key: &str) -> Option<Value> {
        let Value::Ref(id) = value else {
            return None;
        };
        match self.heap.get(*id) {
            Object::Record { fields, .. } => fields.iter().find(|(name, _)| name == key).map(|(_, v)| v.clone()),
            _ => None,
        }
    }

    /// The texts of a list, or of the one text.
    pub fn texts(&self, value: &Value) -> Vec<String> {
        match value {
            Value::Text(text) => vec![text.to_string()],
            Value::Ref(id) => match self.heap.get(*id) {
                Object::Tuple(items) => items.iter().flat_map(|item| self.texts(item)).collect(),
                Object::List(items) => self.texts(items),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Calls a method that a database library gives to what it returned.
    pub fn library_method(
        &mut self,
        frame: &mut Frame,
        receiver: &Value,
        name: &str,
        arguments: &[Value],
        query: &str,
    ) -> Option<Value> {
        match receiver {
            Value::Model(model) if name == "post" => {
                self.saved_hook(model, arguments);
                Some(Value::Unknown)
            }
            Value::Model(model) => self
                .mongoose_static(frame, model, name, arguments, query)
                .or_else(|| self.orm_static(frame, model, name, arguments, query)),
            Value::Client(client) => self.orm_repository(frame, client, name, arguments, query),
            Value::Builder(builder) => self.drizzle_step(frame, builder, name, arguments),
            Value::Schema(schema) => Some(self.schema_method(schema, name, arguments)),
            Value::Ref(_) | Value::Union(_) => self.result_method(frame, receiver, name, arguments),
            _ => None,
        }
    }
}
