//! Assignments, `delete` and the names that a pattern binds.
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::names::may_be_secret;
use crate::typescript::stored_secrets::value::{Flavour, Id, Object, Row, Value};
use crate::typescript::syntax::{Kind, Node, Pattern};

fn set_field(fields: &mut Vec<(String, Value)>, name: &str, value: &Value) {
    fields.retain(|(field, _)| field != name);
    fields.push((name.to_string(), value.clone()));
}

/// A secret column is put back or taken off the row, and any other field is kept as it is.
fn put_row(row: &mut Row, name: &str, value: &Value) {
    if !may_be_secret(name) {
        set_field(&mut row.fields, name, value);
    } else if matches!(value, Value::Empty | Value::Flag(_) | Value::Text(_)) {
        row.remove(name);
    } else {
        row.add(name);
    }
}

/// What `+=` and the like leave behind.
fn compounded(old: Value, operator: &str, new: Value) -> Value {
    match (operator, &old, &new) {
        ("+=", Value::Text(start), Value::Text(end)) => Value::Text(format!("{start}{end}").into()),
        _ => Value::union(old, new),
    }
}

impl Machine<'_> {
    /// Takes a column off a row or a record, wherever it came from.
    pub fn drop_column(&mut self, value: &Value, column: &str) {
        for one in value.each() {
            if let Value::Ref(id) = one {
                self.drop_from(id, column);
            }
        }
    }

    fn drop_from(&mut self, id: Id, column: &str) {
        let inner = match self.heap.get_mut(id) {
            Object::Row(row) => {
                row.remove(column);
                Vec::new()
            }
            Object::Record { fields, spreads, .. } => {
                fields.retain(|(name, _)| name != column);
                spreads.clone()
            }
            Object::List(items) => vec![items.clone()],
            _ => Vec::new(),
        };
        for value in &inner {
            self.drop_column(value, column);
        }
    }

    pub fn put(&mut self, object: &Value, name: &str, value: &Value) {
        for one in object.each() {
            match one {
                Value::Ref(id) => self.put_object(id, name, value),
                Value::Request(id) => self.put_request(id, name, value),
                _ => {}
            }
        }
    }

    fn put_request(&mut self, id: Id, name: &str, value: &Value) {
        if let Object::Record { fields, .. } = self.heap.get_mut(id) {
            set_field(fields, name, value);
        }
    }

    fn put_object(&mut self, id: Id, name: &str, value: &Value) {
        match self.heap.get_mut(id) {
            Object::Row(row) => put_row(row, name, value),
            Object::Record { fields, spreads, .. } => {
                set_field(fields, name, value);
                let spreads = spreads.clone();
                for spread in &spreads {
                    self.drop_column(spread, name);
                }
            }
            Object::Instance { fields, .. } => set_field(fields, name, value),
            _ => {}
        }
    }

    pub(in crate::typescript::stored_secrets::eval) fn write(
        &mut self,
        frame: &mut Frame,
        (target, operator): (&Node, &str),
        value: &Node,
    ) -> Value {
        if let Kind::Member(object, name) = &target.kind {
            return self.write_member(frame, (object, name), (operator, value));
        }
        let mut found = self.eval(frame, value);
        if operator != "=" && matches!(target.kind, Kind::Name(_)) {
            found = compounded(self.eval(frame, target), operator, found);
        }
        match &target.kind {
            Kind::Name(name) => self.assign(frame, name, found.clone()),
            Kind::Index(object, index) => self.write_index(frame, (object, index), &found),
            _ => {}
        }
        found
    }

    fn write_member(
        &mut self,
        frame: &mut Frame,
        (object, name): (&Node, &str),
        (operator, value): (&str, &Node),
    ) -> Value {
        let object = self.eval(frame, object);
        if let Some(found) = self.written(frame, (&object, name), value) {
            return found;
        }
        let found = self.eval(frame, value);
        let found = match operator {
            "=" => found,
            _ => compounded(self.member(&object, name), operator, found),
        };
        self.put(&object, name, &found);
        found
    }

    /// `object[index] = found`.
    fn write_index(&mut self, frame: &mut Frame, (object, index): (&Node, &Node), found: &Value) {
        let object = self.eval(frame, object);
        if let Value::Text(name) = self.eval(frame, index) {
            self.put(&object, &name, found);
        } else if let Value::Ref(id) = object
            && let Object::List(items) = self.heap.get_mut(id)
        {
            *items = found.clone();
        }
    }

    fn delete_column(&mut self, object: &Value, name: &str) {
        for one in object.each() {
            let Value::Ref(id) = one else {
                continue;
            };
            match self.heap.get_mut(id) {
                Object::Row(row) if matches!(row.flavour, Flavour::Document | Flavour::Instance) => {
                    row.failed_delete |= may_be_secret(name);
                }
                _ => self.drop_column(&Value::Ref(id), name),
            }
        }
    }

    pub fn delete_key(&mut self, object: &Value, key: &Value) {
        match key {
            Value::Text(name) => self.delete_column(object, name),
            _ => self.blank(object, 0),
        }
    }

    pub(in crate::typescript::stored_secrets::eval) fn delete(&mut self, frame: &mut Frame, target: &Node) {
        match &target.kind {
            Kind::Member(object, name) => {
                let object = self.eval(frame, object);
                self.delete_column(&object, name);
            }
            Kind::Index(object, index) => {
                let object = self.eval(frame, object);
                let index = self.eval(frame, index);
                self.delete_key(&object, &index);
            }
            _ => {}
        }
    }

    pub fn bind(&mut self, frame: &mut Frame, pattern: &Pattern, value: Value) {
        match pattern {
            Pattern::Name(name) => self.declare(frame.scope, name, value),
            Pattern::Object(fields, rest) => self.bind_object(frame, (fields, rest.as_deref()), &value),
            Pattern::Array(items) => self.bind_array(frame, items, &value),
        }
    }

    fn bind_object(&mut self, frame: &mut Frame, (fields, rest): (&[(String, Pattern)], Option<&str>), value: &Value) {
        for (name, inner) in fields {
            let found = self.member(value, name);
            self.bind(frame, inner, found);
        }
        let Some(rest) = rest else {
            return;
        };
        let copy = self.copy(value, false, 0);
        for (name, _) in fields {
            self.drop_column(&copy, name);
        }
        self.declare(frame.scope, rest, copy);
    }

    fn bind_array(&mut self, frame: &mut Frame, items: &[Option<Pattern>], value: &Value) {
        let taken = items
            .iter()
            .enumerate()
            .filter_map(|(at, inner)| Some((at, inner.as_ref()?)));
        for (at, inner) in taken {
            let found = self.element(value, at);
            self.bind(frame, inner, found);
        }
    }

    /// What `[a, b] = value` gives the name at `at`.
    fn element(&mut self, value: &Value, at: usize) -> Value {
        for one in value.each() {
            let Value::Ref(id) = one else {
                continue;
            };
            if let Some(found) = self.element_of(id, at) {
                return found;
            }
        }
        Value::Unknown
    }

    fn element_of(&self, id: Id, at: usize) -> Option<Value> {
        match self.heap.get(id) {
            Object::Tuple(items) => Some(items.get(at).cloned().unwrap_or(Value::Unknown)),
            Object::List(items) => Some(items.clone()),
            Object::Record { fields, .. } => {
                let (_, rows) = fields.iter().find(|(name, _)| name == "rows")?;
                Some(if at == 0 { rows.clone() } else { Value::Unknown })
            }
            _ => None,
        }
    }
}
