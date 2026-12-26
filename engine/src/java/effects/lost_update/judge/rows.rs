use super::super::data::{Hold, Keys, Read};
use super::super::values::{Value, names};
use super::super::walk::Walk;

impl Walk<'_> {
    pub(in super::super) fn is_created(&self, read: &Read) -> bool {
        self.created.iter().any(|row| {
            let same = read.transaction == Some(row.transaction) && read.entity.as_deref() == Some(&*row.entity);
            same && read.keys.iter().any(|(_, key)| key.meets(&row.key))
        })
    }

    pub(in super::super) fn loaded_before(&self, read: &Read) -> bool {
        self.reads.iter().enumerate().any(|(number, earlier)| {
            let same = earlier.managed && earlier.column.is_none() && earlier.transaction == read.transaction;
            same && !earlier.locked && self.same_row(number, read.entity.as_deref(), &read.keys)
        })
    }

    pub(in super::super) fn covers(&self, hold: &Hold, read: &Read) -> bool {
        if hold.transaction != read.transaction && hold.transaction.is_some() {
            return false;
        }
        let shown = hold
            .keys
            .iter()
            .any(|(_, value)| value.ways().iter().all(Value::is_key));
        let same = |(_, held): &(String, Value)| read.keys.iter().any(|(_, key)| key.meets(held));
        let through = |(_, key): &(String, Value)| hold.row.is_some_and(|row| key.comes_from(row));
        let unclear = |(_, key): &(String, Value)| key.ways().iter().any(|way| self.is_unclear(way));
        !shown || hold.keys.iter().any(same) || read.keys.iter().any(through) || read.keys.iter().any(unclear)
    }

    fn is_unclear(&self, key: &Value) -> bool {
        match key {
            Value::Unknown => true,
            Value::Made(_) => self.class_made(key).is_none(),
            Value::Field(inner, _) | Value::Item(inner, _) => self.is_unclear(inner),
            _ => false,
        }
    }

    pub fn same_row(&self, number: usize, entity: Option<&str>, keys: &Keys) -> bool {
        let read = &self.reads[number];
        let id = read.entity.as_deref().and_then(|entity| self.world.tables.id(entity));
        let of_the_object = |(column, value): &(String, Value)| {
            let name = id
                .as_deref()
                .filter(|id| self.is_id(read.entity.as_deref(), id, column));
            name.is_some_and(|id| value.meets(&Value::Row(number).field(id)))
        };
        if keys.iter().any(of_the_object) {
            return true;
        }
        let named = |column: &str| self.key_name(entity, column);
        let of_read = |column: &str| self.key_name(read.entity.as_deref(), column);
        let partner = |(column, value): &(String, Value)| {
            keys.iter()
                .find(|(other, _)| named(other) == of_read(column))
                .map(|(_, other)| other.meets(value))
        };
        let answers: Vec<Option<bool>> = read.keys.iter().map(partner).collect();
        !answers.is_empty() && answers.iter().all(|answer| *answer == Some(true))
    }

    fn is_id(&self, entity: Option<&str>, id: &str, column: &str) -> bool {
        let stored = entity.map(|entity| self.world.tables.column(entity, id));
        column == names::plain(id) || stored.as_deref() == Some(column)
    }

    fn key_name(&self, entity: Option<&str>, column: &str) -> String {
        let id = entity.and_then(|entity| self.world.tables.id(entity));
        match id {
            Some(id) if self.is_id(entity, &id, column) => "id".to_string(),
            _ => column.to_string(),
        }
    }
}
