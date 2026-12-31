//! What a call gives: a function of the project is run, a library is modelled, and anything else may have changed what
//! it was given.
mod construct;
mod database;
mod lists;

use super::{Frame, Machine};
use crate::typescript::stored_secrets::state::query::written;
use crate::typescript::stored_secrets::value::Value;
use crate::typescript::syntax::{Kind, Node};

/// Calls that read what they are given and change nothing.
const HARMLESS: &[&str] = &[
    "console", "logger", "log", "Boolean", "String", "Number", "Array", "Object", "JSON",
];

/// What a function is given: the call, its arguments as written and as values.
#[derive(Clone, Copy)]
pub struct Given<'a> {
    pub callee: &'a Node,
    pub nodes: &'a [Node],
    pub arguments: &'a [Value],
}

/// A call such as `object.name(nodes)`.
pub struct MethodCall<'a> {
    pub callee: &'a Node,
    pub object: &'a Node,
    pub name: &'a str,
    pub nodes: &'a [Node],
}

/// A method that is asked of a value.
pub struct Method<'a> {
    pub receiver: &'a Value,
    pub name: &'a str,
    pub arguments: &'a [Value],
    pub query: &'a str,
}

impl Machine<'_> {
    pub fn arguments(&mut self, frame: &mut Frame, nodes: &[Node]) -> Vec<Value> {
        nodes.iter().map(|node| self.eval(frame, node)).collect()
    }

    pub(super) fn call(&mut self, frame: &mut Frame, callee: &Node, nodes: &[Node]) -> Value {
        if let Some(found) = self.framework(frame, callee, nodes) {
            return found;
        }
        if let Kind::Member(object, name) = &callee.kind {
            let call = MethodCall {
                callee,
                object,
                name,
                nodes,
            };
            return self.method_call(frame, &call);
        }
        let target = self.eval(frame, callee);
        let arguments = self.arguments(frame, nodes);
        let given = Given {
            callee,
            nodes,
            arguments: &arguments,
        };
        self.apply(frame, target, given)
    }

    fn method_call(&mut self, frame: &mut Frame, call: &MethodCall) -> Value {
        if let Some(found) = self.database_call(frame, call) {
            return found;
        }
        let receiver = self.eval(frame, call.object);
        if let Some(found) = self.declaring_method(frame, &receiver, call) {
            return found;
        }
        if let Value::Responder(kind) = receiver {
            return self.respond(frame, (kind, call.name), call.nodes);
        }
        self.value_method(frame, call, &receiver)
    }

    /// A method of a list, of what a library returned, or a function that the value holds.
    fn value_method(&mut self, frame: &mut Frame, call: &MethodCall, receiver: &Value) -> Value {
        let arguments = self.arguments(frame, call.nodes);
        let query = written(call.callee);
        let method = Method {
            receiver,
            name: call.name,
            arguments: &arguments,
            query: &query,
        };
        if let Some(found) = self.array_method(&method) {
            return found;
        }
        if let Some(found) = self.library_method(frame.module, &method) {
            return found;
        }
        let target = self.member(receiver, call.name);
        let given = Given {
            callee: call.callee,
            nodes: call.nodes,
            arguments: &arguments,
        };
        self.apply(frame, target, given)
    }

    pub fn apply(&mut self, frame: &mut Frame, target: Value, given: Given) -> Value {
        match target {
            Value::Function(closure) => {
                let before = self.found.all.len();
                let found = self.invoke(&closure, given.arguments, false);
                self.relocate(frame, (given.nodes, given.arguments), before);
                found
            }
            Value::Union(all) => {
                let each: Vec<Value> = all.iter().map(|one| self.apply(frame, one.clone(), given)).collect();
                each.into_iter().fold(Value::Unknown, Value::union)
            }
            Value::Done => {
                self.signed_in(given.arguments);
                Value::Unknown
            }
            Value::Package(source, path) => self
                .package(frame, (&source, &path), given)
                .unwrap_or_else(|| self.unread(given)),
            _ => self.unread(given),
        }
    }

    /// `done(null, user)` of `deserializeUser`.
    fn signed_in(&mut self, arguments: &[Value]) {
        if let Some(found) = arguments.get(1) {
            let known = self.facts.user.take().unwrap_or(Value::Unknown);
            self.facts.user = Some(Value::union(known, found.clone()));
        }
    }

    /// A function that cannot be read may have changed its arguments, and runs the functions it is given.
    fn unread(&mut self, call: Given) -> Value {
        if HARMLESS.contains(&call.callee.root()) || HARMLESS.contains(&call.callee.last_name()) {
            return Value::Unknown;
        }
        let mut given = None;
        for argument in call.arguments {
            match argument {
                Value::Function(closure) => {
                    let arguments = self.arguments_for(&closure.function);
                    self.invoke(&closure.clone(), &arguments, false);
                    given = Some(argument.clone());
                }
                argument => self.blank(argument, 0),
            }
        }
        given.unwrap_or(Value::Unknown)
    }
}
