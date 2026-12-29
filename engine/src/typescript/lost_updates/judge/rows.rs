//! Whether a write goes to the row a number was read from.
use super::{Via, Write};
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::names::{plain, same_table};
use crate::typescript::lost_updates::value::Value;

fn same_column(left: &str, right: &str) -> bool {
    let id = |column: &str| matches!(plain(column).as_str(), "id");
    plain(left) == plain(right) || (id(left) && id(right))
}

/// Whether two conditions name one row.
pub fn share_key(left: &[(String, Value)], right: &[(String, Value)]) -> bool {
    left.iter()
        .any(|(column, value)| right.iter().any(|(other, known)| same_column(column, other) && value.same(known)))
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
            signed_in(value)
                .is_some_and(|owner| read.key.iter().any(|(_, known)| signed_in(known).as_ref() == Some(&owner)))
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
