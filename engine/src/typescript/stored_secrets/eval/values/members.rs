use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::names::may_be_secret;
use crate::typescript::stored_secrets::value::{Id, Object, Row, Value};
use crate::typescript::syntax::Class;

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
            Value::Class(class, module) => self.of_class(&class.clone(), *module, name),
            Value::Request(id) => match name {
                "user" => self.user(*id),
                _ => Value::Unknown,
            },
            _ => Value::Unknown,
        }
    }

    fn of_class(&mut self, class: &Class, module: usize, name: &str) -> Value {
        let property = class.properties.iter().find(|property| property.name == name);
        if let Some(node) = property.and_then(|property| property.value.clone()) {
            let mut frame = self.frame_of(module);
            return self.eval(&mut frame, &node);
        }
        let method = class.methods.iter().find(|method| method.name == name).cloned();
        let frame = self.frame_of(module);
        method.map_or(Value::Unknown, |method| frame.closure(method))
    }

    pub fn frame_of(&mut self, module: usize) -> Frame {
        let scope = self.module(module);
        let scope = self.scope(Some(scope));
        Frame::new(module, scope)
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
        if row.secrets.iter().any(|column| column == name) {
            Value::Secret(name.to_string(), id)
        } else {
            Value::Copied(id)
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
            Object::Instance { class, module, fields } => match fields.iter().find(|(field, _)| field == name) {
                Some((_, value)) => value.clone(),
                None => self.declared_member((&class, module), id, name),
            },
        }
    }

    /// A method or property of the class of an instance.
    fn declared_member(&mut self, (class, module): (&Class, usize), id: Id, name: &str) -> Value {
        let method = class.methods.iter().find(|method| method.name == name).cloned();
        let property = class.properties.iter().find(|property| property.name == name);
        let node = property.and_then(|property| property.value.clone());
        if method.is_none() && node.is_none() {
            return Value::Unknown;
        }
        let mut frame = self.frame_of(module);
        frame.this = Some(Value::Ref(id));
        match (method, node) {
            (Some(method), _) => frame.closure(method),
            (None, Some(node)) => self.eval(&mut frame, &node),
            (None, None) => Value::Unknown,
        }
    }

    pub fn index(&mut self, object: &Value, index: &Value) -> Value {
        match index {
            Value::Text(name) => self.member(object, name),
            _ => self.item(object),
        }
    }
}
