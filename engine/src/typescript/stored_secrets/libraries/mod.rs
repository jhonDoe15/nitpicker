//! What the database libraries give back.
mod data;
mod drizzle;
mod mongoose;
mod orm;
mod prisma;
mod result;

use super::eval::{Machine, Method};
use super::models::Model;
use super::state::query::{Selection, Site};
use super::value::{Flavour, Library, Object, Row, Value};
use crate::wording::capitalized;
use std::collections::HashSet;

fn flavour(library: Library) -> Flavour {
    match library {
        Library::Mongoose => Flavour::Document,
        Library::Sequelize => Flavour::Instance,
        Library::TypeOrm => Flavour::Entity,
        _ => Flavour::Plain,
    }
}

/// Puts the columns that the query takes on the row.
fn take_columns(row: &mut Row, model: &Model, selection: &Selection) {
    let secrets: HashSet<&str> = model.secrets().into_iter().map(|column| column.name.as_str()).collect();
    for column in &model.columns {
        if !selection.takes(&column.name, column.hidden) {
            continue;
        }
        if secrets.contains(column.name.as_str()) && !model.opaque {
            row.secrets.push(column.name.clone());
        } else {
            row.others.push(column.name.clone());
        }
        if column.excluded {
            row.excluded.push(column.name.clone());
        }
    }
}

impl Machine<'_> {
    /// A row of a model as a query with `selection` gives it.
    pub fn fetch(&mut self, model: &Model, selection: &Selection, site: &Site) -> Value {
        self.fetch_at(model, selection, (site, 0))
    }

    pub fn fetch_at(&mut self, model: &Model, selection: &Selection, (site, depth): (&Site, usize)) -> Value {
        let mut row = Row::new(&model.name, model.library, flavour(model.library));
        row.query = Some(site.clone());
        row.unwritten.clone_from(&model.unwritten);
        take_columns(&mut row, model, selection);
        for (field, inner) in &selection.relations {
            if let Some(value) = self.relation_rows(model, (field, inner), (site, depth)) {
                row.fields.push((field.clone(), value));
            }
        }
        self.heap.row(row)
    }

    /// The row or rows that a relation of the query brings along.
    fn relation_rows(
        &mut self,
        model: &Model,
        (field, selection): (&str, &Selection),
        (site, depth): (&Site, usize),
    ) -> Option<Value> {
        let relation = model.relation(field).filter(|_| depth < 3)?;
        let target = self.models.find(model.library, &relation.target)?.clone();
        let value = self.fetch_at(&target, selection, (site, depth + 1));
        Some(if relation.many { self.heap.list(value) } else { value })
    }

    /// A row of a model that no schema of the project declares: its columns show in what the code does with it.
    pub fn unknown_row(&mut self, name: &str, library: Library, site: &Site) -> Value {
        let mut row = Row::new(&capitalized(name), library, Flavour::Plain);
        row.open = true;
        row.query = Some(site.clone());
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
    pub fn library_method(&mut self, module: usize, method: &Method) -> Option<Value> {
        match method.receiver {
            Value::Model(model) if method.name == "post" => {
                self.saved_hook(model, method.arguments);
                Some(Value::Unknown)
            }
            Value::Model(model) => self
                .mongoose_static(module, model, method)
                .or_else(|| self.orm_static(module, model, method)),
            Value::Client(client) => self.orm_repository(module, client, method),
            Value::Builder(builder) => self.drizzle_step(module, builder, method),
            Value::Schema(schema) => Some(self.schema_method(schema, method.name, method.arguments)),
            Value::Ref(_) | Value::Union(_) => self.result_method(module, method),
            _ => None,
        }
    }
}
