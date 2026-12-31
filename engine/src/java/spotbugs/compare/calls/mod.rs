//! Calls and lambdas: the value a call gives, as javac boxes and unboxes, and a lambda body as its own method.
pub mod collections;
pub mod kinds;
pub mod known;
pub mod relate;
pub mod report;

pub use report::Found;

use super::values::{BOOLEAN, Frame, Origin, Value, Walk};
use crate::engine::source::named_children;
use crate::java::types::expr::{Binding, Receiver};
use crate::java::types::model::Type;
use tree_sitter::Node;

impl<'a> Walk<'_, 'a> {
    pub fn call(&mut self, node: Node<'a>) -> Value {
        let context = self.context;
        let mut held = None;
        if let Some(object) = node.child_by_field_name("object") {
            let receiver = context.resolver.receiver(object);
            if !matches!(object.kind(), "super" | "this") && !matches!(receiver, Some(Receiver::Static(_))) {
                held = Some(self.eval(object));
            }
        }
        let arguments: Vec<Node> = node.child_by_field_name("arguments").map_or_default(named_children);
        let values: Vec<Value> = arguments.iter().map(|argument| self.eval(*argument)).collect();
        let Some(found) = context.resolver.resolve_call(node) else {
            return self.plain(self.kind_of(node));
        };
        self.note_equals(node, &found, held.as_ref(), &values);
        if self.wanted.contains(&node.id()) {
            self.judge(node, &found, held.as_ref(), &values);
        }
        let boxing = found.declaring == BOOLEAN
            && found.method.name == "valueOf"
            && matches!(found.method.parameters.as_slice(), [Type::Primitive("boolean")]);
        if let (true, Some(value)) = (boxing, values.first()) {
            let inner = self.boxed(value.clone(), Some(&Type::Primitive("boolean")));
            return (self.fresh(Origin::Boxed(inner.0)), Some(Type::class(BOOLEAN)));
        }
        let unboxing = found.declaring == BOOLEAN && found.method.name == "booleanValue";
        if let (true, Some(object)) = (unboxing, held) {
            return (self.fresh(Origin::Unboxed(object.0)), Some(Type::Primitive("boolean")));
        }
        let kind = self.generic_result(node).or_else(|| Some(found.method.returns.clone()));
        let string = super::kinds::of_call(&found, !found.method.is_static);
        match super::called(context, node, &found) {
            Some(label) => (self.kinded(Origin::Call(label), string), kind),
            None => (self.kinded(Origin::Plain, string), kind),
        }
    }

    /// A lambda body: its own method, whose first parameters are the locals it captures.
    pub fn lambda(&mut self, node: Node<'a>) {
        let saved = (std::mem::take(&mut self.env), self.frame, self.public);
        self.frame = Frame::Lambda(0);
        self.public = false;
        if let Some(parameters) = node.child_by_field_name("parameters") {
            let names: Vec<Node> = if parameters.kind() == "identifier" {
                vec![parameters]
            } else {
                named_children(parameters)
            };
            for parameter in names {
                let name = if parameter.kind() == "identifier" {
                    Some(parameter)
                } else {
                    parameter.child_by_field_name("name")
                };
                if let Some(name) = name {
                    let kind =
                        self.context
                            .resolver
                            .binding(name, self.context.text(name))
                            .and_then(|bound| match bound {
                                Binding::Local(kind) => kind,
                                Binding::Field(..) => None,
                            });
                    let value = self.parameter(kind.clone());
                    self.declare(self.context.text(name), value, kind);
                    if let Some(local) = self.env.locals.last_mut() {
                        local.bare = true;
                    }
                }
            }
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.eval(body);
        }
        (self.env, self.frame, self.public) = saved;
    }
}
