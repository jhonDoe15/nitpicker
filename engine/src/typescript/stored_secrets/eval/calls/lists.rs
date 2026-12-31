//! Methods of lists and promises that hand their callback what the receiver holds.
use super::Method;
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::value::{Closure, Object, Value};
use std::sync::Arc;

fn callback(method: &Method) -> Option<Arc<Closure>> {
    match method.arguments.first() {
        Some(Value::Function(closure)) => Some(closure.clone()),
        _ => None,
    }
}

impl Machine<'_> {
    fn is_list(&self, value: &Value) -> bool {
        match value {
            Value::Ref(id) => matches!(self.heap.get(*id), Object::List(_) | Object::Tuple(_)),
            _ => false,
        }
    }

    pub(super) fn array_method(&mut self, method: &Method) -> Option<Value> {
        let receiver = method.receiver;
        match method.name {
            "repeat" | "padStart" | "padEnd" if matches!(receiver, Value::Text(_)) => Some(receiver.clone()),
            "forEach" if matches!(receiver, Value::Unknown) => {
                let closure = callback(method)?;
                self.invoke(&closure, &[Value::Unknown], false);
                Some(Value::Empty)
            }
            "then" => Some(self.then(method)),
            "catch" | "finally" if !self.is_list(receiver) => Some(receiver.clone()),
            "map" | "forEach" | "filter" | "find" | "findLast" | "flatMap" | "sort" | "some" | "every"
            | "findIndex"
                if self.is_list(receiver) =>
            {
                Some(self.iterated(method))
            }
            _ => None,
        }
    }

    fn then(&mut self, method: &Method) -> Value {
        match callback(method) {
            Some(closure) => self.invoke(&closure, std::slice::from_ref(method.receiver), false),
            None => method.receiver.clone(),
        }
    }

    fn iterated(&mut self, method: &Method) -> Value {
        let item = self.item(method.receiver);
        let second = if method.name == "sort" {
            item.clone()
        } else {
            Value::Unknown
        };
        let given = [item.clone(), second, method.receiver.clone()];
        let found = match callback(method) {
            Some(closure) => self.invoke(&closure, &given, false),
            None => Value::Unknown,
        };
        match method.name {
            "map" => self.heap.list(found),
            "flatMap" => {
                let item = self.item(&found);
                self.heap.list(item)
            }
            "filter" | "sort" => method.receiver.clone(),
            "find" | "findLast" => item,
            _ => Value::Unknown,
        }
    }
}
