//! The objects of the build's own classes that the code makes, with what their constructors, setters and the methods
//! they are handed to put in their fields.
use super::lookups::{captured, slot};
use super::values::{Bound, Given, Tracer};
use crate::java::bytecode::code::opcodes::{INVOKESTATIC, NEW, PUTFIELD};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::Sources;
use crate::java::effects::flow::origins::Origins;
use std::rc::Rc;

/// Calls without code in the build that may write any property of an object they are given.
const FILLERS: &[&str] = &[
    "copy",
    "map",
    "update",
    "merge",
    "populate",
    "fill",
    "patch",
    "readerForUpdating",
    "apply",
];

/// What was put in a field, by its name; `None` is a value nothing is known of.
type Put = (String, Option<Given>);

pub struct Object {
    pub class: String,
    fields: Vec<Put>,
}

impl Object {
    fn empty(class: &str) -> Given {
        Given::Object(Rc::new(Object {
            class: class.to_string(),
            fields: Vec::new(),
        }))
    }

    pub fn field(&self, name: &str) -> Option<Given> {
        let puts: Vec<_> = self
            .fields
            .iter()
            .filter(|(field, _)| field == name)
            .map(|(_, given)| given)
            .collect();
        if puts.iter().any(|given| given.is_none()) {
            return None;
        }
        let set = puts
            .into_iter()
            .flatten()
            .rfind(|given| !matches!(given, Given::Nothing));
        Some(set.cloned().unwrap_or(Given::Nothing))
    }

    /// One of two objects of a class: what either was given.
    pub fn or(&self, other: &Object) -> Option<Object> {
        (self.class == other.class).then(|| self.with(other.fields.clone()))
    }

    pub fn with(&self, puts: Vec<Put>) -> Object {
        Object {
            class: self.class.clone(),
            fields: self.fields.iter().cloned().chain(puts).collect(),
        }
    }
}

/// Tells the object asked about among the values of a method.
type Holds<'h> = &'h dyn Fn(Sources<'_>) -> bool;

/// The field a setter that has no code in the build writes, by its name.
fn property(call: &Member) -> Option<String> {
    let rest = call
        .name
        .strip_prefix("set")
        .filter(|_| descriptor::argument_count(&call.desc) == 1)?;
    let mut letters = rest.chars();
    letters
        .next()
        .map(|first| first.to_lowercase().chain(letters).collect())
}

pub struct Made<'t, 'a> {
    tracer: &'t Tracer<'a>,
    at: &'t Bound,
    depth: usize,
}

impl<'t, 'a> Made<'t, 'a> {
    pub fn new(tracer: &'t Tracer<'a>, at: &'t Bound, depth: usize) -> Made<'t, 'a> {
        Made { tracer, at, depth }
    }

    /// The object a `new` makes, with every constructor and setter call that may be on it in the method.
    pub fn object(&self, node: u32, class: &str) -> Option<Given> {
        if !self.tracer.program.index.is_project(class) {
            return None;
        }
        let fields = self
            .tracer
            .once((self.at.flow.id, node as usize), None, || self.changes(node, class))?;
        Some(Given::Object(Rc::new(Object {
            class: class.to_string(),
            fields,
        })))
    }

    /// Whether `node` is an `Optional` asked for its value or a fallback.
    pub fn falls_back(&self, node: u32) -> bool {
        let call = self.at.flow.call(node as usize);
        call.is_some_and(|call| &*call.owner == "java/util/Optional" && call.name.starts_with("orElse"))
    }

    /// The new object that `node` gives, with what the method changes on it. An `Optional` gives the one it falls
    /// back to, as `find(...).orElseGet(Row::new)` does.
    pub fn given(&self, node: u32) -> Option<Rc<Object>> {
        let (flow, index) = (&self.at.flow, node as usize);
        let given = match flow
            .call(index)
            .filter(|_| self.falls_back(node))
            .map(|call| &*call.name)
        {
            Some("orElse") => self.tracer.value(self.at, flow.argument(index, 0), self.depth + 1),
            Some("orElseGet") => self.supplied(index),
            _ => self.tracer.value(self.at, Some(&[node]), self.depth),
        };
        let Given::Object(object) = given? else { return None };
        if flow.is(index, NEW) {
            return Some(object);
        }
        let changes = self.changes(node, &object.class)?;
        Some(Rc::new(object.with(changes)))
    }

    /// What the function object that the call takes gives back.
    fn supplied(&self, call: usize) -> Option<Given> {
        let program = self.tracer.program;
        let made = program.lambdas(&self.at.flow);
        let supplier = made.iter().find(|made| made.consumer == Some(call))?;
        if let Some(constructor) = supplier.reference.as_ref().filter(|target| &*target.name == "<init>") {
            let class = constructor.owner.to_string();
            let flow = self.tracer.body(&class, constructor)?;
            let body = Bound {
                flow,
                slots: vec![(0, Object::empty(&class))],
            };
            let fields = Made::new(self.tracer, &body, self.depth + 1).puts(0)?;
            return Some(Given::Object(Rc::new(Object { class, fields })));
        }
        let [body] = &captured(self.tracer, self.at, supplier)[..] else {
            return None;
        };
        self.tracer.returned(body, None, self.depth + 1)
    }

    /// What the method puts in the fields of the object that `node` gives, `None` when a call may write any of them.
    fn changes(&self, node: u32, class: &str) -> Option<Vec<Put>> {
        let origins = Origins::new(&self.at.flow);
        let holds = |value: Sources<'_>| origins.identity(Some(value)).terminals.items().contains(&node);
        self.written(node as usize + 1, class, &holds)
    }

    /// What the method puts in the fields of the object in a parameter slot, itself or through the methods it hands
    /// it to.
    pub fn puts(&self, slot: u32) -> Option<Vec<Put>> {
        let flow = &self.at.flow;
        if self.depth > super::values::DEPTH || !flow.analyzed() {
            return None;
        }
        let known = self.at.slots.iter().find(|(known, _)| *known == slot);
        let class = match known {
            Some((_, Given::Object(object))) => object.class.clone(),
            _ => flow.owner_name().to_string(),
        };
        let origins = Origins::new(flow);
        let holds = |value: Sources<'_>| origins.identity(Some(value)).parameters.items().contains(&slot);
        let key = (flow.id, usize::MAX - slot as usize);
        self.tracer
            .once(key, Some(Vec::new()), || self.written(0, &class, &holds))
    }

    fn written(&self, from: usize, class: &str, holds: Holds<'_>) -> Option<Vec<Put>> {
        let flow = &self.at.flow;
        let mut fields = Vec::new();
        for index in from..flow.len() {
            if let Some(field) = flow.field(index).filter(|_| flow.is(index, PUTFIELD)) {
                let operands = flow.operands(index);
                if operands.first().is_some_and(|value| holds(value)) {
                    let given = self.tracer.value(self.at, operands.get(1).copied(), self.depth + 1);
                    fields.push((field.name.to_string(), given));
                }
            } else if let Some(call) = flow.call(index) {
                fields.extend(self.called(index, call, class, holds)?);
            } else if flow.dynamic(index).is_some() {
                fields.extend(self.kept(index, class, holds)?);
            }
        }
        Some(fields)
    }

    /// What a call puts in the fields of the object when it is called on it or is handed it.
    fn called(&self, index: usize, call: &Member, class: &str, holds: Holds<'_>) -> Option<Vec<Put>> {
        let flow = &self.at.flow;
        let operands = flow.operands(index);
        let own = usize::from(!flow.is(index, INVOKESTATIC));
        let taken: Vec<usize> = (0..operands.len()).filter(|at| holds(operands[*at])).collect();
        if taken.is_empty() {
            return Some(Vec::new());
        }
        if !self.tracer.step() {
            return None;
        }
        let on_it = own == 1 && taken[0] == 0;
        let empty = Object::empty(if on_it && &*call.name == "<init>" {
            &call.owner
        } else {
            class
        });
        let receiver = on_it.then(|| empty.clone());
        let known = |value: Sources<'_>| holds(value).then(|| empty.clone());
        let Some(body) = self
            .tracer
            .bound_with(self.at, index, call, receiver, self.depth + 1, &known)
        else {
            let fills = taken.iter().any(|at| *at >= own) && FILLERS.iter().any(|name| call.name.starts_with(name));
            return if on_it {
                self.outside(index, call)
            } else {
                (!fills).then(Vec::new)
            };
        };
        let mut found = Vec::new();
        for at in taken {
            let slot = if at < own {
                0
            } else {
                body.flow.parameter_slot(at - own)
            };
            found.extend(Made::new(self.tracer, &body, self.depth + 1).puts(slot)?);
        }
        Some(found)
    }

    /// What a function object that captures the object puts in its fields.
    fn kept(&self, index: usize, class: &str, holds: Holds<'_>) -> Option<Vec<Put>> {
        let operands = self.at.flow.operands(index);
        let made = self.tracer.program.lambdas(&self.at.flow);
        let mut found = Vec::new();
        for (position, _) in operands.iter().enumerate().filter(|(_, value)| holds(value)) {
            for made in made.iter().filter(|made| made.index == index) {
                for flow in &made.bodies {
                    let slot = slot(flow, position);
                    let body = Bound {
                        flow: flow.clone(),
                        slots: vec![(slot, Object::empty(class))],
                    };
                    found.extend(Made::new(self.tracer, &body, self.depth + 1).puts(slot)?);
                }
                let outside = made.reference.as_ref().filter(|_| made.bodies.is_empty());
                found.extend(outside.and_then(|call| property(call)).map(|name| (name, None)));
            }
        }
        Some(found)
    }

    /// What a method outside the build puts in the fields of the object it is called on: a setter the value it is
    /// given, and a constructor with arguments anything.
    fn outside(&self, index: usize, call: &Member) -> Option<Vec<Put>> {
        if &*call.name == "<init>" {
            return (descriptor::argument_count(&call.desc) == 0).then(Vec::new);
        }
        let given = || {
            self.tracer
                .value(self.at, self.at.flow.argument(index, 0), self.depth + 1)
        };
        Some(property(call).map(|name| (name, given())).into_iter().collect())
    }
}
