//! Whether a write puts back a number that was read from the same row, and nothing stands between.
mod message;
mod protection;
mod rows;

use super::eval::{Machine, identity};
use super::names;
use super::value::{Client, Derived, Old, Value};
use std::rc::Rc;

pub use message::Finding;
pub use rows::moves_state;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Via {
    /// A statement or a call that names the row by a condition.
    Update,
    /// The row object is written back.
    Save,
    /// A model or table is updated by a condition, past the row that was read.
    ModelUpdate,
}

pub struct Column {
    pub name: String,
    pub value: Value,
    pub at: u32,
    /// The file the place of this number is in.
    pub file: usize,
}

pub struct Write {
    pub client: Rc<Client>,
    pub tx: Option<usize>,
    pub table: Option<String>,
    /// How the code names the table, the model or the row.
    pub owner: String,
    pub row: Option<usize>,
    /// The equalities of the condition.
    pub key: Vec<(String, Value)>,
    /// Columns that the condition only limits.
    pub limits: Vec<String>,
    pub data: Vec<Column>,
    pub via: Via,
}

/// A number that is lost when two requests write it.
pub struct Hit {
    pub part: Rc<Old>,
    pub derived: Derived,
    pub reason: Option<String>,
    pub id: usize,
}

impl Machine<'_> {
    fn hit(&mut self, column: &Column, write: &Write) -> Option<Hit> {
        let derived = self.parts(&column.value)?;
        for part in &derived.parts {
            let table = write.table.as_deref().unwrap_or_default();
            if !part.summed
                || names::plain(&part.column) != names::plain(&column.name)
                || names::is_left_alone(&column.name, &part.shown, table)
                || !self.same_row(part.row, write)
            {
                continue;
            }
            if let Some(reason) = self.unprotected(part.row, write) {
                let id = identity(&**part);
                let part = part.clone();
                return Some(Hit {
                    part,
                    derived,
                    reason,
                    id,
                });
            }
        }
        None
    }

    /// Judges one write and then holds what it locks.
    pub fn write(&mut self, write: Write) {
        let mut hits = Vec::new();
        let mut places = Vec::new();
        for column in &write.data {
            let Some(hit) = self.hit(column, &write) else {
                continue;
            };
            let place = hit.derived.place.map(|(file, at, _)| (file, at));
            places.push(place.unwrap_or((column.file, column.at)));
            hits.push((column.name.clone(), hit));
        }
        if let Some(place) = places.into_iter().min()
            && self.project.sources[place.0].serves
        {
            let finding = self.finding(&write, hits);
            self.findings.entry(place).or_insert(finding);
        }
        self.hold_written(&write);
    }
}
