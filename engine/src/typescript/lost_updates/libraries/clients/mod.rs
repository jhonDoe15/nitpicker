//! What every library does: read a row, hold it, run work in a transaction, and read a condition.
mod classes;
mod declare;
pub use declare::database_of_import;
mod globals;
mod methods;
pub mod transactions;

use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::judge::{Column, Via, Write, moves_state};
use crate::typescript::lost_updates::value::rows::{Held, Lock, Row};
use crate::typescript::lost_updates::value::{Client, Item, Table, Value};
use std::rc::Rc;

/// The equalities of a condition, and the columns it only limits.
#[derive(Default)]
pub struct Condition {
    pub key: Vec<(String, Value)>,
    pub limits: Vec<String>,
}

impl Condition {
    pub fn add(&mut self, column: &str, value: &Value) {
        match value {
            Value::Object(items) => {
                if let Some(equal) = value.get("equals").or_else(|| value.get("$eq")) {
                    self.key.push((column.to_string(), equal.clone()));
                } else if items.iter().any(|item| is_operator(&item.key)) {
                    self.limits.push(column.to_string());
                } else {
                    items.iter().for_each(|item| self.add(&item.key, &item.value));
                }
            }
            _ => self.key.push((column.to_string(), value.clone())),
        }
    }

    /// A condition as a plain object, as most libraries write it.
    pub fn of(value: &Value) -> Condition {
        let mut condition = Condition::default();
        condition.object(value);
        condition
    }

    pub fn object(&mut self, value: &Value) {
        if let Value::Object(items) = value {
            items.iter().for_each(|item| self.add(&item.key, &item.value));
        }
    }

    pub fn id(id: Value) -> Condition {
        match id {
            Value::Object(_) => Condition::of(&id),
            id => Condition {
                key: vec![("id".into(), id)],
                limits: Vec::new(),
            },
        }
    }
}

fn is_operator(key: &str) -> bool {
    let key = key.trim_start_matches('$');
    [
        "gt",
        "gte",
        "lt",
        "lte",
        "not",
        "ne",
        "in",
        "nin",
        "notIn",
        "contains",
        "startsWith",
        "exists",
    ]
    .contains(&key)
}

pub fn items(value: &Value) -> &[Item] {
    match value {
        Value::Object(items) => items,
        _ => &[],
    }
}

impl Machine<'_> {
    pub fn tx_of(&self, client: &Client) -> Option<usize> {
        let ambient = self
            .ambient
            .filter(|_| self.ambient_libraries.contains(&client.library));
        client.tx.or_else(|| self.open.get(&client.id).copied()).or(ambient)
    }

    pub fn read(&mut self, client: &Rc<Client>, table: Option<Rc<Table>>, condition: Condition) -> usize {
        let mut row = Row::new(client.clone());
        row.tx = self.tx_of(client);
        row.table = table;
        row.key = condition.key;
        self.new_row(row)
    }

    /// A row lock taken with the read.
    pub fn lock(&mut self, row: usize) {
        let read = &self.rows[row];
        let tx = read.tx;
        let held = tx.map(|tx| Held {
            tx,
            table: read.table.as_ref().map(|table| table.name.clone()),
            key: read.key.clone(),
            after: row,
        });
        self.rows[row].lock = Lock::Read(tx);
        self.held.extend(held.filter(|held| !held.key.is_empty()));
    }

    pub fn hold(&mut self, tx: usize, table: Option<String>, key: Vec<(String, Value)>) {
        if !key.is_empty() {
            let after = self.rows.len();
            self.held.push(Held { tx, table, key, after });
        }
    }

    pub fn fresh(&mut self, client: &Rc<Client>, table: Option<Rc<Table>>) -> Value {
        let row = self.read(client, table, Condition::default());
        self.rows[row].fresh = true;
        Value::Row(row)
    }
}

impl Machine<'_> {
    pub fn columns(&self, data: &Value) -> Vec<Column> {
        let columns = items(data)
            .iter()
            .filter(|item| &*item.key != "...")
            .map(|item| Column {
                name: item.key.to_string(),
                value: item.value.get("set").unwrap_or(&item.value).clone(),
                at: item.at,
                file: self.file,
            });
        columns.collect()
    }

    /// A write through a table or a model, by a condition.
    pub fn update(&mut self, client: &Rc<Client>, table: &str, condition: Condition, data: &Value, via: Via) {
        let write = Write {
            tx: self.tx_of(client),
            client: client.clone(),
            table: Some(table.to_string()),
            owner: table.to_string(),
            row: None,
            key: condition.key,
            limits: condition.limits,
            data: self.columns(data),
            via,
        };
        self.write(write);
    }

    /// The rows a write leaves locked, and the claim it makes by changing the state in its own condition.
    pub fn hold_written(&mut self, write: &Write) {
        if let Some(tx) = write.tx {
            self.hold(tx, write.table.clone(), write.key.clone());
        }
        let claims: Vec<&String> = write
            .key
            .iter()
            .filter(|(column, value)| {
                write
                    .data
                    .iter()
                    .any(|set| moves_state(column, value, &set.name, &set.value, false))
            })
            .map(|(column, _)| column)
            .collect();
        if claims.is_empty() {
            return;
        }
        let key = write
            .key
            .iter()
            .filter(|(column, _)| !claims.contains(&column))
            .cloned()
            .collect();
        self.claimed.push(Held {
            tx: 0,
            table: write.table.clone(),
            key,
            after: 0,
        });
    }

    /// Writes a row object back: every number that was changed in it and in what it holds.
    pub fn save(&mut self, row: usize, tx: Option<usize>, extra: Vec<Column>) {
        if !self.rows[row].saveable {
            return;
        }
        let mut data = extra;
        for each in 0..self.rows.len() {
            if !self.owners(each).contains(&row) {
                continue;
            }
            let changes = std::mem::take(&mut self.rows[each].changes);
            data.extend(changes.into_iter().map(|(name, change)| Column {
                name,
                value: change.value,
                at: change.at,
                file: change.file,
            }));
        }
        let read = &self.rows[row];
        let table = read.table.as_ref().map(|table| table.name.clone());
        let write = Write {
            client: read.client.clone(),
            tx,
            owner: table.clone().unwrap_or_default(),
            table,
            row: Some(row),
            key: read.key.clone(),
            limits: Vec::new(),
            data,
            via: Via::Save,
        };
        self.write(write);
    }
}
