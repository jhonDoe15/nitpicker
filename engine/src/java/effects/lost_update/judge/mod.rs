pub mod databases;
pub mod places;
mod protection;
mod reasons;
mod rows;
pub mod settings;

use super::data::{Change, Library, Query};
use super::values::sums::{changed, stored_in};
use super::values::{Value, names};
use super::walk::{Site, Walk};
use crate::java::effects::flow::method::MethodFlow;
pub use reasons::Reason;
use std::rc::Rc;

pub struct Finding {
    pub flow: Rc<MethodFlow>,
    pub index: usize,
    pub values: Vec<String>,
    pub columns: Vec<String>,
    pub library: Library,
    pub reason: Reason,
    pub stored: Option<(Rc<MethodFlow>, usize)>,
}

pub(super) struct Target<'t> {
    object: Option<&'t Value>,
    entity: Option<&'t str>,
    query: Option<&'t Query>,
    library: Library,
    field: &'t str,
    column: String,
}

impl Walk<'_> {
    pub fn entity_of(&self, object: &Value) -> Option<String> {
        match object {
            Value::Row(read) => self.reads[*read].entity.clone(),
            Value::Item(inner, _) => self.entity_of(inner),
            Value::Field(inner, name) => {
                let owner = self.entity_of(inner)?;
                self.world.tables.relation(&owner, name).map(|relation| relation.target)
            }
            Value::Made(_) => self.class_made(object).map(|class| class.to_string()),
            _ => None,
        }
    }

    fn library_of(&self, object: &Value) -> Option<Library> {
        object.row().map(|read| self.reads[read].library)
    }

    pub fn commit(&mut self, transaction: usize) {
        let managed = |walk: &Self, way: &Value| {
            let read = way.row().map(|read| &walk.reads[read]);
            read.is_some_and(|read| read.managed && read.transaction == Some(transaction))
        };
        for number in 0..self.changes.len() {
            let change = &self.changes[number];
            if !change.judged && change.object.ways().iter().any(|way| managed(self, way)) {
                self.judge_change(number, Library::Jpa, None);
            }
        }
    }

    pub fn save(&mut self, object: &Value, library: Library, at: Site) {
        let members = self.members(object);
        for number in 0..self.changes.len() {
            let change = &self.changes[number];
            let saved = |way: &Value| {
                members
                    .iter()
                    .any(|member| member == way || matches!(way, Value::Item(list, _) if **list == *member))
            };
            let whole = change.object.ways().iter().any(saved);
            if !change.judged && whole && self.leads(change.at, at) {
                self.judge_change(number, library, Some(at));
            }
        }
        self.create(object);
    }

    fn judge_change(&mut self, number: usize, library: Library, stored: Option<Site>) {
        let change = &self.changes[number];
        if change.guarded {
            return;
        }
        let rows: Vec<&Value> = change.object.ways().iter().filter(|way| self.is_a_row(way)).collect();
        let known = |way: &Value| self.class_made(way).is_some() || *way == Value::Nothing;
        if change
            .object
            .ways()
            .iter()
            .any(|way| !rows.contains(&way) && !known(way))
        {
            return;
        }
        let mut reason = None;
        for row in &rows {
            let Some(entity) = self.entity_of(row) else { return };
            if !self.world.tables.stored(&entity, &change.field) || names::one_writer(&entity) {
                return;
            }
            let of_a_row = self.library_of(row);
            if of_a_row.is_some_and(|own| own != library) {
                return;
            }
            let column = self.world.tables.column(&entity, &change.field);
            let target = Target {
                object: Some(row),
                entity: Some(&entity),
                query: None,
                library,
                field: &change.field,
                column,
            };
            match self.unprotected(&target, &change.value) {
                Some(found) => reason = reason.or(Some((found, entity))),
                None => return,
            }
        }
        let Some(((reason, frame), entity)) = reason else {
            return;
        };
        let column = self.world.tables.column(&entity, &change.field);
        if !names::counted(&change.field) || !names::counted(&column) {
            return;
        }
        let value = format!(
            "{}.{}",
            entity.rsplit(['/', '$']).next().unwrap_or(&entity),
            change.field
        );
        let place = self.place(change, frame);
        let field = names::slot(&change.owner, &change.field);
        self.changes[number].judged = true;
        self.add_finding(place, (value, field), library, reason, stored);
    }

    fn is_a_row(&self, way: &Value) -> bool {
        let is_new = |id: &Value| self.created.iter().any(|row| row.generated && row.key == *id);
        way.row().is_some()
            || self
                .class_made(way)
                .and_then(|_| self.id_of(way))
                .is_some_and(|id| !is_new(&id))
    }

    fn id_of(&self, object: &Value) -> Option<Value> {
        let entity = self.entity_of(object)?;
        let id = self.world.tables.id(&entity)?;
        Some(self.read_field(object, &id, self.now)).filter(|id| id.ways().iter().any(Value::is_key))
    }

    pub fn judge_query(&mut self, query: Query) {
        if !names::counted(&query.shown) || names::one_writer(&query.table) || self.guarded() {
            return;
        }
        let entity = query.entity.as_deref();
        let (library, field, column) = (query.library, query.shown.as_str(), query.column.clone());
        let target = Target {
            object: None,
            entity,
            query: Some(&query),
            library,
            field,
            column,
        };
        let Some((reason, frame)) = self.unprotected(&target, &query.value) else {
            return;
        };
        let through =
            |change: &&Change| change.value == query.value && names::plain(&change.field) == names::plain(field);
        let change = self.changes.iter().rev().find(through);
        let place = change.map_or_else(|| self.lowest(query.at, frame), |change| self.place(change, frame));
        let table = query
            .table
            .rsplit(['/', '$', '.'])
            .next()
            .unwrap_or(&query.table)
            .trim_matches(['"', '`']);
        let field = names::slot(&query.table, &query.shown);
        let value = format!("{table}.{}", query.shown);
        self.add_finding(place, (value, field), query.library, reason, Some(query.at));
    }

    fn unprotected(&self, target: &Target, value: &Value) -> Option<(Reason, usize)> {
        let stored = |value: &Value| self.is_stored(target, value);
        let frame = changed(value, &stored)?;
        let mut sources = Vec::new();
        stored_in(value, &stored, &mut sources);
        let mut found = None;
        for source in sources {
            let read = match &source {
                Value::Number(read) => *read,
                other => other.row()?,
            };
            let reason = self.lost(target, read, &source)?;
            found = found.or(Some(reason));
        }
        found.map(|reason| (reason, frame))
    }

    fn is_stored(&self, target: &Target, value: &Value) -> bool {
        match value {
            Value::Number(number) => {
                let read = &self.reads[*number];
                read.column.as_deref() == Some(target.column.as_str())
                    && self.same_table(target, read.entity.as_deref(), &read.table)
                    && self.same_target_row(target, *number)
            }
            Value::Field(object, field) => {
                let Some(entity) = self.entity_of(object) else {
                    return false;
                };
                if self.world.tables.column(&entity, field) != target.column {
                    return false;
                }
                if target.object == Some(&**object) {
                    return true;
                }
                let Value::Row(number) = **object else { return false };
                self.same_table(target, Some(&entity), &entity) && self.same_target_row(target, number)
            }
            _ => false,
        }
    }

    fn same_table(&self, target: &Target, entity: Option<&str>, table: &str) -> bool {
        let tables = &self.world.tables;
        let other = target.query.map_or("", |query| &query.table);
        match (target.entity, entity) {
            (Some(one), Some(another)) => one == another,
            (Some(one), None) => tables.is_table(one, table),
            (None, Some(another)) => tables.is_table(another, other),
            (None, None) => names::plain(table) == names::plain(other),
        }
    }

    fn same_target_row(&self, target: &Target, number: usize) -> bool {
        if let Some(query) = target.query {
            return self.same_row(number, target.entity, &query.keys);
        }
        match target.object {
            Some(Value::Row(row)) if *row == number => true,
            Some(Value::Row(row)) => {
                let keys = &self.reads[*row].keys;
                self.same_row(number, target.entity, keys)
                    || self
                        .id_key(target)
                        .is_some_and(|keys| self.same_row(number, target.entity, &keys))
            }
            Some(Value::Made(_)) => self
                .id_key(target)
                .is_some_and(|keys| self.same_row(number, target.entity, &keys)),
            _ => false,
        }
    }

    fn id_key(&self, target: &Target) -> Option<Vec<(String, Value)>> {
        let id = self.world.tables.id(target.entity?)?;
        Some(vec![(names::plain(&id), self.id_of(target.object?)?)])
    }
}
