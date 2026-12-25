//! `ClassScanner`'s checks of a type, a method call and a field access against the signatures, with the walk up a
//! class's ancestors that finds a method or field where an ancestor declares it.
use crate::java::bytecode::descriptor;
use crate::java::forbidden_apis::lookup::{Classes, Meta, POLYMORPHIC_DESC};
use crate::java::forbidden_apis::signatures::Signatures;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// What a visit of an ancestor answers: go on, stop climbing above it, or a finding.
pub enum Flow {
    Next,
    Stop,
    Found(String),
}

type Visit<'v> = dyn FnMut(&Meta, bool, bool) -> Flow + 'v;

pub struct Checker<'a> {
    classes: &'a Classes,
    signatures: &'a Signatures,
    local: RefCell<HashMap<String, Option<Arc<Meta>>>>,
}

impl<'a> Checker<'a> {
    pub fn new(classes: &'a Classes, signatures: &'a Signatures) -> Checker<'a> {
        Checker {
            classes,
            signatures,
            local: RefCell::default(),
        }
    }

    pub fn meta(&self, name: &str) -> Option<Arc<Meta>> {
        if let Some(known) = self.local.borrow().get(name) {
            return known.clone();
        }
        let meta = self.classes.meta(name);
        self.local.borrow_mut().insert(name.to_string(), meta.clone());
        meta
    }

    fn related(&self, name: &str) -> Option<Arc<Meta>> {
        if name.starts_with('[') { None } else { self.meta(name) }
    }

    /// `checkClassUse`: an array stands for its element type; only a class has a signature.
    pub fn class_use(&self, name: &str, what: &str) -> Option<String> {
        let element = name.trim_start_matches('[');
        let object = if element.len() == name.len() {
            element
        } else {
            descriptor::object_name(element)?
        };
        let printout = self.signatures.class(object)?;
        Some(format!("Forbidden {what} use: {printout}"))
    }

    fn climb(
        &self,
        cls: &Meta,
        previous_in_runtime: bool,
        interfaces_first: bool,
        visit: &mut Visit,
    ) -> Option<String> {
        if interfaces_first {
            if let Some(found) = self.interfaces(cls, previous_in_runtime, interfaces_first, visit) {
                return Some(found);
            }
        }
        if let Some(found) = self.superclass(cls, previous_in_runtime, interfaces_first, visit) {
            return Some(found);
        }
        if interfaces_first {
            None
        } else {
            self.interfaces(cls, previous_in_runtime, interfaces_first, visit)
        }
    }

    fn visited(
        &self,
        ancestor: &Meta,
        cls: &Meta,
        previous_in_runtime: bool,
        as_interface: bool,
        order: (bool, &mut Visit),
    ) -> Option<String> {
        let (interfaces_first, visit) = order;
        match visit(ancestor, as_interface, previous_in_runtime) {
            Flow::Stop => None,
            Flow::Found(found) => Some(found),
            Flow::Next => self.climb(ancestor, cls.runtime, interfaces_first, visit),
        }
    }

    fn superclass(
        &self,
        cls: &Meta,
        previous_in_runtime: bool,
        interfaces_first: bool,
        visit: &mut Visit,
    ) -> Option<String> {
        let ancestor = self.related(cls.super_name.as_deref()?)?;
        self.visited(&ancestor, cls, previous_in_runtime, false, (interfaces_first, visit))
    }

    fn interfaces(
        &self,
        cls: &Meta,
        previous_in_runtime: bool,
        interfaces_first: bool,
        visit: &mut Visit,
    ) -> Option<String> {
        for name in &cls.interfaces {
            let Some(ancestor) = self.related(name) else { continue };
            if let Some(found) = self.visited(&ancestor, cls, previous_in_runtime, true, (interfaces_first, visit)) {
                return Some(found);
            }
        }
        None
    }

    /// `visitAncestors`: the class itself when `with_self`, then its superclass and interfaces upwards.
    pub fn ancestors(&self, cls: &Meta, with_self: bool, interfaces_first: bool, visit: &mut Visit) -> Option<String> {
        if with_self {
            match visit(cls, cls.interface, cls.runtime) {
                Flow::Stop => return None,
                Flow::Found(found) => return Some(found),
                Flow::Next => {}
            }
        }
        self.climb(cls, cls.runtime, interfaces_first, visit)
    }

    fn object(&self, internal: &str) -> Option<String> {
        if let Some(found) = self.class_use(internal, "class/interface") {
            return Some(found);
        }
        let cls = self.meta(internal)?;
        self.ancestors(
            &cls,
            false,
            false,
            &mut |ancestor, as_interface, previous_in_runtime| {
                if previous_in_runtime && ancestor.non_portable() {
                    return Flow::Next;
                }
                let what = if as_interface { "interface" } else { "class" };
                self.class_use(&ancestor.name, what).map_or(Flow::Next, Flow::Found)
            },
        )
    }

    /// `checkType` of an internal name, or of an array descriptor when the name starts with `[`.
    pub fn type_name(&self, name: &str) -> Option<String> {
        if name.starts_with('[') {
            self.descriptor(name)
        } else {
            self.object(name)
        }
    }

    /// `checkType` of a field, array or method descriptor; a method's banned types come out together.
    pub fn descriptor(&self, desc: &str) -> Option<String> {
        match desc.as_bytes().first()? {
            b'(' => {
                let parts = std::iter::once(descriptor::returns(desc)).chain(descriptor::arguments(desc));
                let found: Vec<String> = parts.filter_map(|part| self.descriptor(part)).collect();
                if found.is_empty() { None } else { Some(found.join("\n")) }
            }
            b'[' => self.descriptor(desc.trim_start_matches('[')),
            b'L' => self.object(descriptor::object_name(desc)?),
            _ => None,
        }
    }

    pub fn annotation(&self, desc: &str) -> Option<String> {
        self.class_use(descriptor::object_name(desc)?, "annotation")
    }

    pub fn method_access(&self, owner: &str, name: &str, desc: &str, virtual_call: bool) -> Option<String> {
        if name == "<clinit>" {
            return None;
        }
        if let Some(found) = self.class_use(owner, "class/interface") {
            return Some(found);
        }
        if let Some(printout) = self.signatures.method(owner, name, desc) {
            return Some(format!("Forbidden method invocation: {printout}"));
        }
        let cls = self.related(owner).filter(|_| name != "<init>")?;
        self.ancestors(&cls, true, false, &mut |ancestor, as_interface, previous_in_runtime| {
            let wanted = if ancestor.is_polymorphic(name) {
                POLYMORPHIC_DESC
            } else {
                desc
            };
            if !ancestor.has_method(name, wanted) {
                return Flow::Next;
            }
            let rest = if virtual_call { Flow::Next } else { Flow::Stop };
            if previous_in_runtime && ancestor.non_portable() {
                return rest;
            }
            if let Some(printout) = self.signatures.method(&ancestor.name, name, wanted) {
                return Flow::Found(format!("Forbidden method invocation: {printout}"));
            }
            if !as_interface {
                if let Some(found) = self.class_use(&ancestor.name, "class") {
                    return Flow::Found(found);
                }
            }
            rest
        })
    }

    pub fn field_access(&self, owner: &str, field: &str) -> Option<String> {
        if let Some(found) = self.class_use(owner, "class/interface") {
            return Some(found);
        }
        if let Some(printout) = self.signatures.field(owner, field) {
            return Some(format!("Forbidden field access: {printout}"));
        }
        let cls = self.related(owner)?;
        self.ancestors(&cls, true, true, &mut |ancestor, as_interface, previous_in_runtime| {
            if !ancestor.has_field(field) {
                return Flow::Next;
            }
            if previous_in_runtime && ancestor.non_portable() {
                return Flow::Stop;
            }
            if let Some(printout) = self.signatures.field(&ancestor.name, field) {
                return Flow::Found(format!("Forbidden field access: {printout}"));
            }
            if !as_interface {
                if let Some(found) = self.class_use(&ancestor.name, "class") {
                    return Flow::Found(found);
                }
            }
            Flow::Stop
        })
    }
}
