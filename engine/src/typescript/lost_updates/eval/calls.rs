//! What a call does: a function of the project, a method of a library, or something the code does not show.
use super::Machine;
use crate::typescript::lost_updates::ir::{Kind, Node};
use crate::typescript::lost_updates::names::is_lock;
use crate::typescript::lost_updates::value::rows::Held;
use crate::typescript::lost_updates::value::{Closure, Value};
use std::rc::Rc;

const SESSIONS: [&str; 6] = [
    "auth",
    "getServerSession",
    "getSession",
    "currentUser",
    "getCurrentUser",
    "useSession",
];

fn called(callee: &Node) -> &str {
    match &callee.kind {
        Kind::Name(name) | Kind::Member(_, name) => name,
        _ => "",
    }
}

impl Machine<'_> {
    pub fn call(&mut self, at: u32, callee: &Node, arguments: &[Node]) -> Value {
        let name = called(callee);
        let (receiver, value) = match &callee.kind {
            Kind::Member(object, _) => (Some((self.eval(object), &**object)), None),
            _ => (None, Some(self.eval(callee))),
        };
        let values: Vec<Value> = arguments.iter().map(|argument| self.eval(argument)).collect();
        let values: Vec<Value> = values.into_iter().map(|value| self.placed(value, at, true)).collect();
        let owner = match &callee.kind {
            Kind::Member(object, _) => called(object),
            _ => "",
        };
        let wraps = (is_lock(name) || is_lock(owner)) && values.iter().any(|value| matches!(value, Value::Function(_)));
        self.locked += u32::from(wraps);
        let found = match (receiver, value) {
            (Some((receiver, object)), _) => self.method(receiver, object, name, values, at),
            (None, Some(value)) => self.plain_call(value, name, values, at),
            (None, None) => Value::Unknown,
        };
        self.locked -= u32::from(wraps);
        found
    }

    fn plain_call(&mut self, value: Value, name: &str, values: Vec<Value>, at: u32) -> Value {
        match value {
            Value::Function(closure) => self.invoke(&closure, values),
            Value::Client(client) => self.client_call(client, values, at),
            Value::Package(source, path) if !source.is_empty() => {
                if SESSIONS.contains(&name) {
                    return self.session();
                }
                self.package_call(&source, &path, values)
            }
            Value::Package(_, path) => self.global_call(&path, values, at),
            _ if SESSIONS.contains(&name) => self.session(),
            _ => self.unseen(name, values),
        }
    }

    /// Runs the callbacks of something the code does not show.
    pub fn unseen(&mut self, name: &str, values: Vec<Value>) -> Value {
        let mut called_back = false;
        for value in &values {
            if let Value::Function(closure) = value {
                let result = self.handled(closure, name);
                self.settle(result);
                called_back = true;
            }
            if let Value::Object(items) = value {
                let handlers: Vec<Rc<Closure>> = items
                    .iter()
                    .filter_map(|item| match &item.value {
                        Value::Function(closure) => Some(closure.clone()),
                        _ => None,
                    })
                    .collect();
                for closure in handlers {
                    self.handled(&closure, name);
                }
            }
        }
        if !called_back {
            self.may_lock(&values);
            if is_lock(name) {
                self.locked += 1;
            }
        }
        Value::Unknown
    }

    /// Runs a function that is handed over. One that takes arguments answers its own events, so what it claims
    /// or locks says nothing about the next one.
    fn handled(&mut self, closure: &Closure, name: &str) -> Value {
        let inputs = self.inputs(&closure.function, name);
        let (claimed, held) = (self.claimed.len(), self.held.len());
        let result = self.invoke(closure, inputs);
        if !closure.function.params.is_empty() {
            self.claimed.truncate(claimed);
            self.held.truncate(held);
        }
        result
    }

    /// A function that is not shown and gets the transaction may lock anything.
    fn may_lock(&mut self, values: &[Value]) {
        for value in values {
            if let Value::Client(client) = value
                && let Some(tx) = client.tx
            {
                self.held.push(Held {
                    tx,
                    table: None,
                    key: Vec::new(),
                    after: self.rows.len(),
                });
            }
        }
    }

    fn method(&mut self, receiver: Value, object: &Node, name: &str, values: Vec<Value>, at: u32) -> Value {
        match receiver {
            Value::Builder(builder) => self.chain(&builder, name, values),
            Value::Client(client) => self.client_method(client, name, values, at),
            Value::Handle(client, table) => self.handle_method(client, table, name, values, at),
            Value::Row(row) => self.row_method(row, object, name, values, at),
            Value::Field(..) if matches!(name, "save" | "update") => match self.as_row(&receiver) {
                Some(row) => self.row_method(row, object, name, values, at),
                None => Value::Unknown,
            },
            Value::Rows(_) | Value::List(_) | Value::Field(..) | Value::Derived(_) | Value::Input(_) => {
                self.value_method(receiver, object, name, values, at)
            }
            Value::Instance(file, class) => {
                let method = self.method_of(file, &class, name);
                match method {
                    Some(closure) => self.invoke(&closure, values),
                    None => self.unseen(name, values),
                }
            }
            Value::Class(file, class) => self.class_method(file, &class, name, values),
            Value::Object(_) => match receiver.get(name).cloned() {
                Some(value) => self.plain_call(value, name, values, at),
                None => self.unseen(name, values),
            },
            Value::Document(client, path) => self.document_method(client, path, name, values),
            Value::Package(source, path) => {
                let path = match &*path {
                    "*" | "default" => name.to_string(),
                    path => format!("{path}.{name}"),
                };
                if source.is_empty() {
                    self.global_call(&path, values, at)
                } else {
                    self.package_call(&source, &path, values)
                }
            }
            _ => self.unseen(name, values),
        }
    }

    pub fn method_of(
        &mut self,
        file: usize,
        class: &crate::typescript::lost_updates::ir::Class,
        name: &str,
    ) -> Option<Closure> {
        let function = class.methods.iter().find(|method| method.name == name)?.clone();
        Some(Closure {
            file,
            function,
            scopes: Vec::new(),
            this: self.instance(file, class),
        })
    }
}
