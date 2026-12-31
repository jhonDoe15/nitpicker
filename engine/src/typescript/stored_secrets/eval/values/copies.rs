//! Which secrets a value holds, and copies of values.
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::value::{Flavour, Id, Object, Row, Value};
use std::collections::HashSet;

/// A secret column that a value holds, and the row it belongs to.
#[derive(Clone)]
pub struct Exposed {
    pub column: String,
    pub row: Id,
}

struct Walk {
    seen: HashSet<Id>,
    excluding: bool,
    found: Vec<Exposed>,
}

impl Walk {
    fn add(&mut self, column: &str, row: Id) {
        if !self.found.iter().any(|one| one.column == column && one.row == row) {
            self.found.push(Exposed {
                column: column.to_string(),
                row,
            });
        }
    }
}

impl Machine<'_> {
    /// Whether a column of a row is still on it when the row is written.
    pub fn holds(&self, row: &Row, column: &str, excluding: bool) -> bool {
        let gone = |list: &[String]| list.iter().any(|name| name == column);
        let secret = crate::typescript::stored_secrets::names::is_secret(
            column,
            &row.model,
            row.others.iter().chain(&row.secrets).map(String::as_str),
        );
        secret
            && !gone(&row.removed)
            && !(row.flavour != Flavour::Plain && gone(&row.unwritten))
            && !(excluding && row.flavour == Flavour::Entity && gone(&row.excluded))
    }

    fn walk(&self, value: &Value, walk: &mut Walk) {
        match value {
            Value::Union(all) => all.iter().for_each(|one| self.walk(one, walk)),
            Value::Ref(id) if walk.seen.insert(*id) => match self.heap.get(*id) {
                Object::Row(row) => {
                    for column in &row.secrets {
                        if self.holds(row, column, walk.excluding) {
                            walk.add(column, *id);
                        }
                    }
                    for (name, value) in &row.fields {
                        if !row.removed.contains(name) {
                            self.walk(value, walk);
                        }
                    }
                }
                Object::Record { fields, spreads, .. } => {
                    for (_, value) in fields {
                        self.walk(value, walk);
                    }
                    for value in spreads {
                        self.walk(value, walk);
                    }
                    self.copied(fields, walk);
                }
                Object::List(items) => self.walk(items, walk),
                Object::Tuple(items) => items.iter().for_each(|item| self.walk(item, walk)),
                Object::Instance { fields, .. } => fields.iter().for_each(|(_, value)| self.walk(value, walk)),
            },
            _ => {}
        }
    }

    /// Secrets copied by name count when the record copies other fields of the same row beside them.
    fn copied(&self, fields: &[(String, Value)], walk: &mut Walk) {
        for (_, value) in fields {
            for one in value.each() {
                let Value::Secret(column, row) = one else {
                    continue;
                };
                let beside = fields
                    .iter()
                    .any(|(_, other)| matches!(other, Value::Copied(of) if *of == row));
                if beside {
                    walk.add(&column, row);
                }
            }
        }
    }

    pub fn exposed(&self, value: &Value, excluding: bool) -> Vec<Exposed> {
        let mut walk = Walk {
            seen: HashSet::new(),
            excluding,
            found: Vec::new(),
        };
        self.walk(value, &mut walk);
        walk.found
    }

    /// A new object with the same content: a spread, `toObject()` or `structuredClone`. With `written`, as JSON
    /// writes it.
    pub fn copy(&mut self, value: &Value, written: bool, depth: usize) -> Value {
        if depth > 6 {
            return value.clone();
        }
        match value {
            Value::Union(all) => {
                let copies: Vec<Value> = all.iter().map(|one| self.copy(one, written, depth + 1)).collect();
                copies.into_iter().fold(Value::Unknown, Value::union)
            }
            Value::Ref(id) => match self.heap.get(*id).clone() {
                Object::Row(mut row) => {
                    if written && row.flavour != Flavour::Plain {
                        let unwritten = std::mem::take(&mut row.unwritten);
                        unwritten.iter().for_each(|column| row.remove(column));
                    }
                    row.flavour = Flavour::Plain;
                    row.failed_delete = false;
                    for (_, value) in &mut row.fields {
                        *value = self.copy(value, written, depth + 1);
                    }
                    self.heap.add(Object::Row(row))
                }
                Object::Record { fields, spreads, open } => {
                    let spreads = spreads.iter().map(|one| self.copy(one, written, depth + 1)).collect();
                    self.heap.add(Object::Record { fields, spreads, open })
                }
                Object::List(items) => {
                    let items = self.copy(&items, written, depth + 1);
                    self.heap.list(items)
                }
                _ => value.clone(),
            },
            _ => value.clone(),
        }
    }

    /// One of the things a list holds.
    pub fn item(&self, value: &Value) -> Value {
        match value {
            Value::Union(all) => all.iter().map(|one| self.item(one)).fold(Value::Unknown, Value::union),
            Value::Ref(id) => match self.heap.get(*id) {
                Object::List(items) => items.clone(),
                Object::Tuple(items) => items.iter().cloned().fold(Value::Unknown, Value::union),
                _ => Value::Unknown,
            },
            _ => Value::Unknown,
        }
    }

    /// Takes every secret off what `value` holds: something that cannot be read got hold of it.
    pub fn blank(&mut self, value: &Value, depth: usize) {
        if depth > 4 {
            return;
        }
        match value {
            Value::Union(all) => all.iter().for_each(|one| self.blank(one, depth + 1)),
            Value::Ref(id) => match self.heap.get_mut(*id) {
                Object::Row(row) => {
                    row.secrets.clear();
                    row.open = false;
                    let fields = row.fields.clone();
                    fields.iter().for_each(|(_, value)| self.blank(value, depth + 1));
                }
                Object::Record { fields, spreads, .. } => {
                    let all: Vec<Value> = fields.iter().map(|(_, v)| v.clone()).chain(spreads.clone()).collect();
                    all.iter().for_each(|value| self.blank(value, depth + 1));
                }
                Object::List(items) => {
                    let items = items.clone();
                    self.blank(&items, depth + 1);
                }
                Object::Tuple(items) => {
                    let items = items.clone();
                    items.iter().for_each(|value| self.blank(value, depth + 1));
                }
                Object::Instance { .. } => {}
            },
            _ => {}
        }
    }
}
