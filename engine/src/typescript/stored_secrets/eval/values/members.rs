use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::names::may_be_secret;
use crate::typescript::stored_secrets::value::{Id, Object, Row, Value};

impl Machine<'_> {
    pub fn member(&mut self, value: &Value, name: &str) -> Value {
        match value {
            Value::Union(all) => {
                let found: Vec<Value> = all.iter().map(|one| self.member(one, name)).collect();
                found.into_iter().fold(Value::Unknown, Value::union)
            }
            Value::Ref(id) => self.of_object(*id, name),
            Value::Model(model) => Value::Column(model.clone(), name.to_string()),
            Value::Namespace(module) => self.exported(*module, name, 0).unwrap_or(Value::Unknown),
            Value::Package(source, path) => {
                let path = match path.as_str() {
                    "" => name.to_string(),
                    path => format!("{path}.{name}"),
                };
                Value::Package(source.clone(), path)
            }
            Value::Class(class, module) => {
                let property = class.properties.iter().find(|property| property.name == name);
                let value = property.and_then(|property| property.value.clone());
                let (module, class) = (*module, class.clone());
                match value {
                    Some(node) => {
                        let mut frame = self.frame_of(module);
                        self.eval(&mut frame, &node)
                    }
                    None => {
                        let method = class.methods.iter().find(|method| method.name == name).cloned();
                        let frame = self.frame_of(module);
                        method.map_or(Value::Unknown, |method| self.closure(method, &frame))
                    }
                }
            }
            Value::Request(id) => match name {
                "user" => self.user(*id),
                _ => Value::Unknown,
            },
            _ => Value::Unknown,
        }
    }

    pub fn frame_of(&mut self, module: usize) -> crate::typescript::stored_secrets::eval::Frame {
        let scope = self.module(module);
        let scope = self.scope(Some(scope));
        crate::typescript::stored_secrets::eval::Frame {
            module,
            scope,
            this: None,
            answers: false,
            returned: Vec::new(),
            branches: 0,
            stopped: false,
            tested: None,
        }
    }

    /// What `req.user` holds: what the middleware of the route put there, or else what the sign-in of the app loads.
    pub fn user(&mut self, request: Id) -> Value {
        let own = match self.heap.get(request) {
            Object::Record { fields, .. } => fields.iter().find(|(name, _)| name == "user").map(|(_, v)| v.clone()),
            _ => None,
        };
        let usual = self.facts.user.clone().filter(|_| !self.facts.unreadable_middleware);
        own.or(usual).unwrap_or(Value::Unknown)
    }

    fn of_row(&mut self, id: Id, row: &Row, name: &str) -> Value {
        if let Some((_, value)) = row.fields.iter().find(|(field, _)| field == name) {
            return value.clone();
        }
        if name == "_doc" || name == "dataValues" {
            return self.copy(&Value::Ref(id), false, 0);
        }
        if !may_be_secret(name) {
            return Value::Copied(id);
        }
        let Object::Row(row) = self.heap.get_mut(id) else {
            return Value::Unknown;
        };
        if row.open && !row.removed.iter().any(|gone| gone == name) {
            row.add(name);
        }
        match row.secrets.iter().any(|column| column == name) {
            true => Value::Secret(name.to_string(), id),
            false => Value::Copied(id),
        }
    }

    fn of_object(&mut self, id: Id, name: &str) -> Value {
        match self.heap.get(id).clone() {
            Object::Record { fields, spreads, .. } => {
                if let Some((_, value)) = fields.iter().find(|(field, _)| field == name) {
                    return value.clone();
                }
                let found: Vec<Value> = spreads.iter().map(|spread| self.member(spread, name)).collect();
                found.into_iter().fold(Value::Unknown, Value::union)
            }
            Object::Row(row) => self.of_row(id, &row, name),
            Object::Tuple(items) => {
                let at = name.parse::<usize>().ok();
                at.and_then(|at| items.get(at)).cloned().unwrap_or(Value::Unknown)
            }
            Object::List(items) => match name.parse::<usize>() {
                Ok(_) => items,
                Err(_) => Value::Unknown,
            },
            Object::Instance { class, module, fields } => {
                if let Some((_, value)) = fields.iter().find(|(field, _)| field == name) {
                    return value.clone();
                }
                let method = class.methods.iter().find(|method| method.name == name).cloned();
                if let Some(method) = method {
                    let mut frame = self.frame_of(module);
                    frame.this = Some(Value::Ref(id));
                    return self.closure(method, &frame);
                }
                let property = class.properties.iter().find(|property| property.name == name);
                let Some(node) = property.and_then(|property| property.value.clone()) else {
                    return Value::Unknown;
                };
                let mut frame = self.frame_of(module);
                frame.this = Some(Value::Ref(id));
                self.eval(&mut frame, &node)
            }
        }
    }

    pub fn index(&mut self, object: &Value, index: &Value) -> Value {
        match index {
            Value::Text(name) => self.member(object, name),
            _ => self.item(object),
        }
    }
}
