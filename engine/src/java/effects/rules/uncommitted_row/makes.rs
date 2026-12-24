//! The objects of the build's own classes that the code makes, with what their constructors and setters put in
//! their fields.
use super::lookups::captured;
use super::values::{Bound, Given, Tracer, is_this};
use crate::java::bytecode::code::opcodes::{INVOKESTATIC, NEW, PUTFIELD};
use crate::java::effects::flow::origins::Origins;
use std::rc::Rc;

/// Calls that may write any property of an object they are given.
const FILLERS: &[&str] = &["copy", "map", "update", "merge", "populate", "fill", "patch", "readerForUpdating", "apply"];

/// What was put in a field, by its name; `None` is a value nothing is known of.
type Put = (String, Option<Given>);

pub struct Object {
    pub class: String,
    fields: Vec<Put>,
}

impl Object {
    pub fn field(&self, name: &str) -> Option<Given> {
        let puts: Vec<_> = self.fields.iter().filter(|(field, _)| field == name).map(|(_, given)| given).collect();
        if puts.iter().any(|given| given.is_none()) {
            return None;
        }
        let set = puts.into_iter().flatten().rfind(|given| !matches!(given, Given::Nothing));
        Some(set.cloned().unwrap_or(Given::Nothing))
    }

    /// One of two objects of a class: what either was given.
    pub fn or(&self, other: &Object) -> Option<Object> {
        (self.class == other.class).then(|| self.with(other.fields.clone()))
    }

    pub fn with(&self, puts: Vec<Put>) -> Object {
        Object { class: self.class.clone(), fields: self.fields.iter().cloned().chain(puts).collect() }
    }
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
        let fields = self.changes(node, class)?;
        Some(Given::Object(Rc::new(Object { class: class.to_string(), fields })))
    }

    /// The new object that `node` gives, with what the method changes on it. An `Optional` gives the one it falls
    /// back to, as `find(...).orElseGet(Row::new)` does.
    pub fn given(&self, node: u32) -> Option<Rc<Object>> {
        let (flow, index) = (&self.at.flow, node as usize);
        let optional = flow.call(index).filter(|call| &*call.owner == "java/util/Optional");
        let given = match optional.map(|call| &*call.name) {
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
            let empty = Given::Object(Rc::new(Object { class: class.clone(), fields: Vec::new() }));
            let flow = self.tracer.body(&class, constructor)?;
            let body = Bound { flow, slots: vec![(0, empty)] };
            let fields = Made::new(self.tracer, &body, self.depth + 1).puts();
            return Some(Given::Object(Rc::new(Object { class, fields })));
        }
        let [body] = &captured(self.tracer, self.at, supplier)[..] else { return None };
        self.tracer.returned(body, None, self.depth + 1)
    }

    /// What the method puts in the fields of the object that `node` gives, `None` when a call may write any of them.
    fn changes(&self, node: u32, class: &str) -> Option<Vec<Put>> {
        let flow = &self.at.flow;
        let origins = Origins::new(flow);
        let mut fields = Vec::new();
        for index in node as usize + 1..flow.len() {
            let Some(call) = flow.call(index) else { continue };
            let reaches = |value: &[u32]| origins.identity(Some(value)).terminals.items().contains(&node);
            let operands = flow.operands(index);
            let from = usize::from(!flow.is(index, INVOKESTATIC));
            let given = || operands.iter().skip(from).any(|value| reaches(value));
            if FILLERS.iter().any(|name| call.name.starts_with(name)) && given() {
                return None;
            }
            if from == 1 && operands.first().is_some_and(|value| reaches(value)) {
                fields.extend(self.called(index, class));
            }
        }
        Some(fields)
    }

    /// What a call on an object of `class` puts in its fields.
    fn called(&self, index: usize, class: &str) -> Vec<Put> {
        let Some(call) = self.at.flow.call(index) else { return Vec::new() };
        let owner = if &*call.name == "<init>" { &*call.owner } else { class };
        let empty = Given::Object(Rc::new(Object { class: owner.to_string(), fields: Vec::new() }));
        let body = self.tracer.bound(self.at, index, call, Some(empty), self.depth + 1);
        body.map(|body| Made::new(self.tracer, &body, self.depth + 1).puts()).unwrap_or_default()
    }

    /// What the method puts in the fields of the object it is called on, itself or through its own methods.
    pub fn puts(&self) -> Vec<Put> {
        let flow = &self.at.flow;
        let mut found = Vec::new();
        if self.depth > super::values::DEPTH || !flow.analyzed() {
            return found;
        }
        let class = match self.at.own() {
            Some(Given::Object(object)) => object.class.clone(),
            _ => flow.owner_name().to_string(),
        };
        for index in 0..flow.len() {
            let operands = flow.operands(index);
            let on_this = |value: Option<&&[u32]>| is_this(flow, value.copied());
            if let Some(field) = flow.field(index).filter(|_| flow.is(index, PUTFIELD) && on_this(operands.first())) {
                let given = self.tracer.value(self.at, operands.get(1).copied(), self.depth + 1);
                found.push((field.name.to_string(), given));
            } else if flow.call(index).is_some() && !flow.is(index, INVOKESTATIC) && on_this(operands.first()) {
                found.extend(self.called(index, &class));
            }
        }
        found
    }
}
