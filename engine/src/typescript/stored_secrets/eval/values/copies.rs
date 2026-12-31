//! Which secrets a value holds, and copies of values.
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::names::is_secret;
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
    known: HashSet<(String, Id)>,
    found: Vec<Exposed>,
}

impl Walk {
    fn add(&mut self, column: &str, row: Id) {
        if self.known.insert((column.to_string(), row)) {
            self.found.push(Exposed {
                column: column.to_string(),
                row,
            });
        }
    }
}

/// Whether a column of a row is still on it when the row is written.
fn holds(row: &Row, column: &str, excluding: bool) -> bool {
    let gone = |list: &[String]| list.iter().any(|name| name == column);
    let secret = is_secret(
        column,
        &row.model,
        row.others.iter().chain(&row.secrets).map(String::as_str),
    );
    secret
        && !gone(&row.removed)
        && !(row.flavour != Flavour::Plain && gone(&row.unwritten))
        && !(excluding && row.flavour == Flavour::Entity && gone(&row.excluded))
}

/// Secrets copied by name count when the record copies other fields of the same row beside them.
fn copied(fields: &[(String, Value)], walk: &mut Walk) {
    let beside: HashSet<Id> = fields
        .iter()
        .filter_map(|(_, value)| match value {
            Value::Copied(row) => Some(*row),
            _ => None,
        })
        .collect();
    for one in fields.iter().flat_map(|(_, value)| value.each()) {
        if let Value::Secret(column, row) = one
            && beside.contains(&row)
        {
            walk.add(&column, row);
        }
    }
}

impl Machine<'_> {
    fn walk(&self, value: &Value, walk: &mut Walk) {
        match value {
            Value::Union(all) => {
                for one in all.iter() {
                    self.walk(one, walk);
                }
            }
            Value::Ref(id) if walk.seen.insert(*id) => self.walk_object(*id, walk),
            _ => {}
        }
    }

    fn walk_all<'a>(&self, values: impl Iterator<Item = &'a Value>, walk: &mut Walk) {
        for value in values {
            self.walk(value, walk);
        }
    }

    fn walk_object(&self, id: Id, walk: &mut Walk) {
        match self.heap.get(id) {
            Object::Row(row) => self.walk_row(id, row, walk),
            Object::Record { fields, spreads, .. } => {
                self.walk_all(fields.iter().map(|(_, value)| value).chain(spreads), walk);
                copied(fields, walk);
            }
            Object::List(items) => self.walk(items, walk),
            Object::Tuple(items) => self.walk_all(items.iter(), walk),
            Object::Instance { fields, .. } => self.walk_all(fields.iter().map(|(_, value)| value), walk),
        }
    }

    fn walk_row(&self, id: Id, row: &Row, walk: &mut Walk) {
        for column in &row.secrets {
            if holds(row, column, walk.excluding) {
                walk.add(column, id);
            }
        }
        let kept = row.fields.iter().filter(|(name, _)| !row.removed.contains(name));
        self.walk_all(kept.map(|(_, value)| value), walk);
    }

    pub fn exposed(&self, value: &Value, excluding: bool) -> Vec<Exposed> {
        let mut walk = Walk {
            seen: HashSet::new(),
            excluding,
            known: HashSet::new(),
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
                Object::Row(row) => self.copy_row(*row, written, depth),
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

    fn copy_row(&mut self, mut row: Row, written: bool, depth: usize) -> Value {
        if written && row.flavour != Flavour::Plain {
            for column in std::mem::take(&mut row.unwritten) {
                row.remove(&column);
            }
        }
        row.flavour = Flavour::Plain;
        row.failed_delete = false;
        for (_, value) in &mut row.fields {
            *value = self.copy(value, written, depth + 1);
        }
        self.heap.add(Object::Row(Box::new(row)))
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
        let held = match value {
            Value::Union(all) => all.iter().cloned().collect(),
            Value::Ref(id) => self.emptied(*id),
            _ => Vec::new(),
        };
        for value in held {
            self.blank(&value, depth + 1);
        }
    }

    /// Takes the secrets off an object and gives what it holds.
    fn emptied(&mut self, id: Id) -> Vec<Value> {
        match self.heap.get_mut(id) {
            Object::Row(row) => {
                row.secrets.clear();
                row.open = false;
                row.fields.iter().map(|(_, value)| value.clone()).collect()
            }
            Object::Record { fields, spreads, .. } => {
                let fields = fields.iter().map(|(_, value)| value.clone());
                fields.chain(spreads.iter().cloned()).collect()
            }
            Object::List(items) => vec![items.clone()],
            Object::Tuple(items) => items.clone(),
            Object::Instance { .. } => Vec::new(),
        }
    }
}
