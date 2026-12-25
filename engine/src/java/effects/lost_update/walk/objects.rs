use super::super::data::{Change, Created, Library};
use super::super::values::{Value, names};
use super::{Kept, Site, Walk};
use std::sync::Arc;

impl Walk<'_> {
    pub fn read_field(&self, object: &Value, name: &str, at: Site) -> Value {
        Value::any(
            object
                .ways()
                .iter()
                .filter(|way| **way != Value::Nothing)
                .map(|way| self.one_field(way, name, at)),
        )
    }

    fn one_field(&self, object: &Value, name: &str, at: Site) -> Value {
        let kept = self.heap.get(&(object.clone(), Arc::from(name)));
        if let Some(kept) = kept.and_then(|kept| kept.iter().rev().find(|kept| self.leads(kept.at, at))) {
            return kept.value.clone();
        }
        if self.rewritten.contains(object) {
            return Value::Unknown;
        }
        match object {
            Value::Row(_) | Value::Field(..) | Value::Item(..) | Value::Parameter(_) => object.field(name),
            Value::Made(_) if self.class_made(object).is_some() => Value::Nothing,
            Value::Made(_) => object.field(name),
            _ => Value::Unknown,
        }
    }

    pub fn write_field(&mut self, object: &Value, owner: &str, name: &Arc<str>, value: &Value, at: Site) {
        for way in object.ways() {
            let kept = Kept {
                value: value.clone(),
                at,
            };
            self.heap.entry((way.clone(), name.clone())).or_default().push(kept);
        }
        let of_a_row = object.ways().iter().any(|way| way.row().is_some());
        let of_a_table = of_a_row || object.ways().iter().any(|way| self.class_made(way).is_some());
        if !of_a_table {
            return;
        }
        if of_a_row {
            self.written.insert(names::slot(owner, name));
        }
        let guarded = self.guarded();
        let mut kept = std::mem::take(&mut self.changes);
        let replaced = |change: &Change| {
            let same = change.field == *name && change.object == *object;
            let put_back = || *value == object.field(name) && self.always(change.at, at);
            same && (value.holds(&change.value) && self.leads(change.at, at) || put_back())
        };
        kept.retain(|change| !replaced(change));
        self.changes = kept;
        if !value.has_a_sum() {
            return;
        }
        self.changes.push(Change {
            object: object.clone(),
            owner: Arc::from(owner),
            field: name.clone(),
            value: value.clone(),
            at,
            guarded,
            judged: false,
        });
    }

    pub fn create(&mut self, object: &Value) {
        let Some(transaction) = self.context.transaction else {
            return;
        };
        for object in self.members(object) {
            let Some(entity) = self.class_made(&object) else {
                continue;
            };
            let Some(id) = self.world.tables.id(&entity) else {
                continue;
            };
            let mut key = self.read_field(&object, &id, self.now);
            let generated = !key.ways().iter().any(Value::is_key);
            if generated {
                key = self.make(None);
                let kept = Kept {
                    value: key.clone(),
                    at: self.now,
                };
                self.heap.entry((object, Arc::from(id))).or_default().push(kept);
            }
            self.created.push(Created {
                transaction,
                entity,
                key,
                generated,
            });
        }
    }

    pub fn delete(&mut self, object: &Value, at: Site) {
        let mut kept = std::mem::take(&mut self.changes);
        kept.retain(|change| change.object != *object || !self.always(change.at, at));
        self.changes = kept;
    }

    pub fn forget_fields(&mut self, object: &Value) {
        self.heap.retain(|(owner, _), _| owner != object);
        self.changes.retain(|change| !change.object.ways().contains(object));
        self.rewritten.remove(object);
    }

    pub fn rewrite(&mut self, object: &Value) {
        for way in object.ways() {
            if !matches!(way, Value::Unknown | Value::Nothing) {
                self.rewritten.insert(way.clone());
            }
        }
    }

    pub fn put_in(&mut self, list: &Value, value: Value) {
        for way in list.ways() {
            if matches!(way, Value::Made(_)) {
                self.lists.entry(way.clone()).or_default().push(value.clone());
            }
        }
    }

    pub fn list_of(&mut self, value: Value) -> Value {
        let list = self.make(None);
        self.put_in(&list, value);
        list
    }

    pub fn contents(&self, list: &Value) -> Option<&Vec<Value>> {
        self.lists.get(list)
    }

    pub fn element(&self, list: &Value, place: Value) -> Value {
        let one = |way: &Value| match self.contents(way) {
            Some(values) => Value::any(values.iter().cloned()),
            None => way.item(place.clone()),
        };
        Value::any(list.ways().iter().map(one))
    }

    pub fn members(&self, value: &Value) -> Vec<Value> {
        let mut found = Vec::new();
        let mut open: Vec<Value> = value.ways().to_vec();
        while let Some(next) = open.pop() {
            if found.contains(&next) {
                continue;
            }
            if let Some(values) = self.contents(&next) {
                open.extend(values.iter().flat_map(|value| value.ways().to_vec()));
            }
            found.push(next);
        }
        found
    }

    pub fn cast(&mut self, value: &Value, class: &str) {
        for way in value.ways() {
            let Value::Row(read) = way else { continue };
            let read = &mut self.reads[*read];
            let stored = || self.world.tables.library(class).is_some() || read.library == Library::MyBatis;
            if read.entity.is_none() && self.world.program.index.is_project(class) && stored() {
                read.entity = Some(class.to_string());
            }
        }
    }
}
