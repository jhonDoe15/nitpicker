//! Whether a write goes to the row a number was read from.
use super::{Via, Write};
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::names::{plain, same_table};
use crate::typescript::lost_updates::value::Value;

fn same_column(left: &str, right: &str) -> bool {
    plain(left) == plain(right)
}

/// Two values that the code shows side by side and that are not one.
fn differ(left: &Value, right: &Value) -> bool {
    let shown = |value: &Value| {
        matches!(
            value,
            Value::Input(_) | Value::Text(_) | Value::Number(_) | Value::Bool(_)
        )
    };
    shown(left) && shown(right) && !left.same(right)
}

/// Whether two conditions name one row: a column they share has one value, and none has two.
pub fn share_key(left: &[(String, Value)], right: &[(String, Value)]) -> bool {
    let pairs = || {
        left.iter().flat_map(|(column, value)| {
            let other = right.iter().filter(move |(other, _)| same_column(column, other));
            other.map(move |(_, known)| (value, known))
        })
    };
    pairs().any(|(value, known)| value.same(known)) && !pairs().any(|(value, known)| differ(value, known))
}

/// Whether an update moves a column away from the value its own condition asks for.
pub fn moves_state(column: &str, asked: &Value, set: &str, value: &Value, summed: bool) -> bool {
    let literal = |value: &Value| matches!(value, Value::Text(_) | Value::Bool(_) | Value::Number(_));
    plain(column) == plain(set)
        && literal(asked)
        && (summed || literal(value) && !value.same(asked) && !(value.is_true() && asked.is_true()))
}

impl Machine<'_> {
    /// The row itself and the documents it is part of.
    pub fn owners(&self, row: usize) -> Vec<usize> {
        let mut found = vec![row];
        while let Some((parent, _)) = &self.rows[*found.last().expect("row")].parent {
            found.push(*parent);
        }
        found
    }

    pub fn same_row(&self, row: usize, write: &Write) -> bool {
        if write.row.is_some_and(|target| self.owners(row).contains(&target)) {
            return true;
        }
        if write.via == Via::Save {
            return write.row == Some(row);
        }
        let read = &self.rows[row];
        let read_table = read.table.as_ref().map(|table| table.name.as_str());
        if let (Some(read_table), Some(written)) = (read_table, write.table.as_deref())
            && !read_table.is_empty()
            && !written.is_empty()
            && !same_table(read_table, written)
        {
            return false;
        }
        let of_session = |value: &Value| match value {
            Value::Field(source, _, _) => self.rows[*source].session.then_some(*source),
            _ => None,
        };
        let signed_in = |value: &Value| match value {
            Value::Input(path) => path
                .rsplit_once('.')
                .map(|(owner, _)| owner)
                .filter(|owner| owner.starts_with("session") || owner.ends_with(".user"))
                .map(str::to_string),
            _ => None,
        };
        let one_session = write.key.iter().any(|(_, value)| {
            signed_in(value).is_some_and(|owner| {
                read.key
                    .iter()
                    .any(|(_, known)| signed_in(known).as_ref() == Some(&owner))
            })
        });
        one_session
            || share_key(&write.key, &read.key)
            || write.key.iter().any(|(column, value)| {
                let own = matches!(value, Value::Field(source, named, _)
                    if *source == row && same_column(column, named));
                let session = of_session(value).is_some_and(|source| {
                    source == row || read.key.iter().any(|(_, known)| of_session(known) == Some(source))
                });
                own || session
            })
    }
}
