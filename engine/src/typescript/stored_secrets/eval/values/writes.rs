//! Assignments, `delete` and the names that a pattern binds.
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::names::may_be_secret;
use crate::typescript::stored_secrets::value::{Flavour, Object, Value};
use crate::typescript::syntax::{Kind, Node, Pattern};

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
            let Value::Ref(id) = one else {
                continue;
            };
            match self.heap.get_mut(id) {
                Object::Row(row) => row.remove(column),
                Object::Record { fields, spreads, .. } => {
                    fields.retain(|(name, _)| name != column);
                    let spreads = spreads.clone();
                    spreads.iter().for_each(|spread| self.drop_column(spread, column));
                }
                Object::List(items) => {
                    let items = items.clone();
                    self.drop_column(&items, column);
                }
                _ => {}
            }
        }
    }

    pub fn put(&mut self, object: &Value, name: &str, value: Value) {
        let empty = matches!(value, Value::Empty | Value::Flag(_) | Value::Text(_));
        for one in object.each() {
            match one {
                Value::Ref(id) => match self.heap.get_mut(id) {
                    Object::Row(row) => {
                        if may_be_secret(name) {
                            match empty {
                                true => row.remove(name),
                                false => row.add(name),
                            }
                        } else {
                            row.fields.retain(|(field, _)| field != name);
                            row.fields.push((name.to_string(), value.clone()));
                        }
                    }
                    Object::Record { fields, spreads, .. } => {
                        fields.retain(|(field, _)| field != name);
                        fields.push((name.to_string(), value.clone()));
                        let spreads = spreads.clone();
                        spreads.iter().for_each(|spread| self.drop_column(spread, name));
                    }
                    Object::Instance { fields, .. } => {
                        fields.retain(|(field, _)| field != name);
                        fields.push((name.to_string(), value.clone()));
                    }
                    _ => {}
                },
                Value::Request(id) => {
                    if let Object::Record { fields, .. } = self.heap.get_mut(id) {
                        fields.retain(|(field, _)| field != name);
                        fields.push((name.to_string(), value.clone()));
                    }
                }
                _ => {}
            }
        }
    }

    pub(in crate::typescript::stored_secrets::eval) fn write(
        &mut self,
        frame: &mut Frame,
        target: &Node,
        operator: &str,
        value: &Node,
    ) -> Value {
        if let Kind::Member(object, name) = &target.kind {
            let object = self.eval(frame, object);
            if let Some(found) = self.written(frame, &object, name, value) {
                return found;
            }
            let found = self.eval(frame, value);
            let found = match operator {
                "=" => found,
                _ => compounded(self.member(&object, name), operator, found),
            };
            self.put(&object, name, found.clone());
            return found;
        }
        let mut found = self.eval(frame, value);
        if operator != "=" && matches!(target.kind, Kind::Name(_)) {
            found = compounded(self.eval(frame, target), operator, found);
        }
        match &target.kind {
            Kind::Name(name) => self.assign(frame, name, found.clone()),
            Kind::Index(object, index) => {
                let object = self.eval(frame, object);
                if let Value::Text(name) = self.eval(frame, index) {
                    self.put(&object, &name, found.clone());
                } else if let Value::Ref(id) = object
                    && let Object::List(items) = self.heap.get_mut(id)
                {
                    *items = found.clone();
                }
            }
            _ => {}
        }
        found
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
            Pattern::Object(fields, rest) => {
                for (name, inner) in fields {
                    let found = self.member(&value, name);
                    self.bind(frame, inner, found);
                }
                if let Some(rest) = rest {
                    let copy = self.copy(&value, false, 0);
                    fields.iter().for_each(|(name, _)| self.drop_column(&copy, name));
                    self.declare(frame.scope, rest, copy);
                }
            }
            Pattern::Array(items) => {
                for (at, inner) in items.iter().enumerate() {
                    let Some(inner) = inner else {
                        continue;
                    };
                    let found = self.element(&value, at);
                    self.bind(frame, inner, found);
                }
            }
        }
    }

    /// What `[a, b] = value` gives the name at `at`.
    fn element(&mut self, value: &Value, at: usize) -> Value {
        for one in value.each() {
            let Value::Ref(id) = one else {
                continue;
            };
            match self.heap.get(id) {
                Object::Tuple(items) => return items.get(at).cloned().unwrap_or(Value::Unknown),
                Object::List(items) => return items.clone(),
                Object::Record { fields, .. } => {
                    if let Some((_, rows)) = fields.iter().find(|(name, _)| name == "rows") {
                        return if at == 0 { rows.clone() } else { Value::Unknown };
                    }
                }
                _ => {}
            }
        }
        Value::Unknown
    }
}
