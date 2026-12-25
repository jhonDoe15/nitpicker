//! What a call runs.
use super::things::{Lib, Thing};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;

/// Longer arguments of a call on the way to another call are left out of its name.
const MAX_ARGUMENTS: usize = 24;

#[derive(Clone, Debug)]
pub enum Callee<'w> {
    /// A function of the project.
    Own(At<'w>),
    /// `names` read from a known object: `order`, `create` of `prisma.order.create()`.
    Method {
        thing: Thing<'w>,
        names: Vec<&'w str>,
    },
    Package {
        package: String,
        path: String,
    },
    Parameter {
        parameter: At<'w>,
        path: Vec<String>,
    },
    Global(String),
    Unknown,
}

impl<'w> World<'w> {
    pub fn callee(&self, call: At<'w>) -> Callee<'w> {
        let Some(callee) = call.callee() else {
            return Callee::Unknown;
        };
        match self.value(callee) {
            Value::Code(code) if code.is_function() => Callee::Own(code),
            Value::Package { package, path } => Callee::Package { package, path },
            Value::Global(name) => Callee::Global(name),
            value => {
                if let Some(method) = self.method(callee) {
                    return method;
                }
                match value {
                    Value::Parameter { parameter, path } => Callee::Parameter { parameter, path },
                    _ => Callee::Unknown,
                }
            }
        }
    }

    /// The nearest known object that the callee is read from.
    fn method(&self, callee: At<'w>) -> Option<Callee<'w>> {
        let (mut from, mut names) = (callee, Vec::new());
        if let Some(thing) = self.thing(callee).filter(|thing| thing.lib != Lib::Own) {
            return Some(Callee::Method {
                thing,
                names: vec!["()"],
            });
        }
        while self.step(1) {
            let object = match from.member() {
                Some((object, name)) => {
                    names.push(name);
                    object
                }
                None => from.callee().filter(|_| from != callee)?,
            };
            if let Some(thing) = self.thing(object) {
                names.reverse();
                return match (thing.lib, names.as_slice()) {
                    (Lib::Own, [name]) => match self.of_member(thing.made, name)? {
                        Value::Code(code) if code.is_function() => Some(Callee::Own(code)),
                        _ => None,
                    },
                    (Lib::Own, _) => None,
                    _ => Some(Callee::Method { thing, names }),
                };
            }
            if object.member().is_none() && from.member().is_none() {
                return None;
            }
            from = object;
        }
        None
    }

    /// The name of what a call runs, as it is written, without long arguments on the way.
    pub fn called(&self, call: At<'w>) -> String {
        let Some(callee) = call.callee() else {
            return String::new();
        };
        let mut text = callee.text().to_string();
        let mut inner = callee;
        while let Some(object) = inner.member().map(|(object, _)| object).or_else(|| inner.callee()) {
            let given = object.callee().map(|name| {
                (
                    object.text(),
                    &object.text()[name.text().len().min(object.text().len())..],
                )
            });
            if let Some((_, arguments)) = given.filter(|(_, arguments)| arguments.len() > MAX_ARGUMENTS) {
                text = text.replace(arguments, "(..)");
            }
            inner = object;
        }
        text.split_whitespace().collect::<Vec<_>>().join("")
    }
}
