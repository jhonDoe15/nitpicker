//! `web/RequestBodies.java`, rule `spring-typed-request-field`: a member a request
//! body binds (through the handlers of controllers, their project supertypes, field types, superclasses and the
//! subtypes of polymorphic types) holds untyped data or collects unknown properties (`@JsonAnySetter`).
mod jackson;

use super::super::layers::Roles;
use super::super::{Classes, Report, utf16_order};
use super::types::{Scope, Ty, name};
use super::untyped::{Untyped, describe};
use crate::java::types::compiled::{CompiledClass, CompiledField, CompiledMethod};
use jackson::{collects_unknown, is_bound_field};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

const RULE: &str = "spring-typed-request-field";
const WEB: &str = "org.springframework.web.bind.annotation.";
const BODIES: [&str; 3] = ["RequestBody", "RequestPart", "ModelAttribute"];
const MESSAGE_HANDLERS: [&str; 2] = [
    "org.springframework.messaging.handler.annotation.MessageMapping",
    "org.springframework.messaging.simp.annotation.SubscribeMapping",
];
const PAYLOAD: &str = "org.springframework.messaging.handler.annotation.Payload";
const HTTP_ENTITY: &str = "org.springframework.http.HttpEntity";
const NEUTRAL: [&str; 9] = [
    "org.jetbrains.annotations.",
    "org.jspecify.",
    "javax.annotation.",
    "jakarta.annotation.",
    "javax.validation.",
    "jakarta.validation.",
    "org.springframework.validation.annotation.",
    "org.springframework.lang.",
    "kotlin.",
];
const POLYMORPHIC: [&str; 2] = [
    "com.fasterxml.jackson.annotation.JsonTypeInfo",
    "com.fasterxml.jackson.annotation.JsonSubTypes",
];
const ACC_SYNTHETIC: u16 = 0x1000;
const ACC_ENUM: u16 = 0x4000;
const DEPTH: usize = 32;

struct Bodies<'a> {
    classes: &'a Classes,
    types: Untyped<'a>,
    found: BTreeMap<String, (String, String)>,
    visited: HashSet<String>,
}

pub fn check(roles: &Roles, report: &mut Report) {
    let classes = report.classes;
    let mut bodies = Bodies {
        classes,
        types: Untyped { classes },
        found: BTreeMap::new(),
        visited: HashSet::new(),
    };
    for controller in roles.controllers(classes) {
        bodies.controller(controller);
    }
    for (owner, detail) in bodies.found.into_values() {
        report.add(RULE, &owner, &detail);
    }
}

/// ArchUnit's `getMethods`: no constructors, initializers, lambda bodies or synthetic accessors.
pub fn declared_methods(class: &CompiledClass) -> impl Iterator<Item = &CompiledMethod> {
    super::super::world::methods(class)
        .filter(|method| !super::code::is_lambda(&method.name) && !super::code::is_accessor(&method.name))
}

/// ArchUnit's `getFullName` of a method: `owner.name(raw, parameter, types)`.
pub fn full_name(classes: &Classes, owner: &str, method: &CompiledMethod) -> String {
    format!(
        "{owner}.{}({})",
        method.name,
        raw_parameters(classes, &method.descriptor).join(", ")
    )
}

/// The raw parameter types of a method descriptor, by ArchUnit's class names.
pub fn raw_parameters(classes: &Classes, descriptor: &str) -> Vec<String> {
    let arguments = super::super::signature::method(descriptor).map_or_default(|found| found.arguments);
    let context = classes.class_context("");
    arguments
        .iter()
        .map(|argument| name(&classes.convert(&context, argument)))
        .collect()
}

fn sorted_methods<'a>(classes: &Classes, owner: &str, class: &'a CompiledClass) -> Vec<&'a CompiledMethod> {
    let mut methods: Vec<(String, &CompiledMethod)> = declared_methods(class)
        .map(|method| (full_name(classes, owner, method), method))
        .collect();
    methods.sort_by(|a, b| utf16_order(&a.0, &b.0));
    methods.into_iter().map(|(_, method)| method).collect()
}

/// The annotations of each parameter, merged over the visible and invisible attributes.
pub fn parameter_annotations(method: &CompiledMethod, index: usize) -> Vec<String> {
    method
        .parameter_attributes
        .iter()
        .filter_map(|attribute| attribute.get(index))
        .flatten()
        .map(|found| found.name.clone())
        .collect()
}

impl Bodies<'_> {
    fn project(&self, class: &str) -> bool {
        self.classes.main.contains_key(class)
    }

    fn controller(&mut self, controller: &str) {
        let mut declaring: Vec<(String, Rc<Scope>)> = Vec::new();
        self.declare(controller, &Rc::default(), &mut declaring, 0);
        let simple = super::types::simple_name(self.classes, controller).to_string();
        for (owner, scope) in declaring {
            let Some(class) = self.classes.class(&owner) else {
                continue;
            };
            for method in sorted_methods(self.classes, &owner, class) {
                let handler = format!("{simple}.{}", method.name);
                for (class, bound) in self.bound_types(&owner, method, &scope) {
                    self.walk(&class, bound, &handler, 0);
                }
            }
        }
    }

    /// The project types that the parameters of a method bind from a request.
    fn bound_types(&self, owner: &str, method: &CompiledMethod, scope: &Rc<Scope>) -> Vec<(String, Rc<Scope>)> {
        let message = MESSAGE_HANDLERS
            .iter()
            .any(|marker| self.classes.meta_in(&method.annotations, marker));
        let raws = raw_parameters(self.classes, &method.descriptor);
        let mut held = Vec::new();
        for (index, ty) in self.classes.parameter_tys(owner, method).iter().enumerate() {
            let raw = raws.get(index).map_or("", String::as_str);
            if self.is_bound(&parameter_annotations(method, index), raw, message) {
                held.extend(self.held_types(ty, scope));
            }
        }
        held
    }

    fn held_types(&self, ty: &Ty, scope: &Rc<Scope>) -> Vec<(String, Rc<Scope>)> {
        let mut held = Vec::new();
        self.types
            .project_types(ty, scope, &mut |class, bound| held.push((class.to_string(), bound)));
        held
    }

    fn declare(&self, class: &str, scope: &Rc<Scope>, sink: &mut Vec<(String, Rc<Scope>)>, depth: usize) {
        if !self.project(class) || sink.iter().any(|(found, _)| found == class) || depth > DEPTH {
            return;
        }
        sink.push((class.to_string(), scope.clone()));
        let (superclass, mut interfaces) = self.classes.supertypes(class);
        interfaces.sort_by(|a, b| utf16_order(&name(a), &name(b)));
        for supertype in superclass.into_iter().chain(interfaces) {
            let bound = self.types.supertype_scope(&supertype, scope);
            self.declare(&self.classes.erasure(&supertype), &bound, sink, depth + 1);
        }
    }

    fn is_bound(&self, annotations: &[String], raw: &str, message: bool) -> bool {
        let marked = |marker: &str| self.classes.meta_in(annotations, marker);
        if BODIES.iter().any(|body| marked(&format!("{WEB}{body}"))) || self.classes.assignable(raw, HTTP_ENTITY) {
            return true;
        }
        message
            && (marked(PAYLOAD)
                || annotations
                    .iter()
                    .all(|found| NEUTRAL.iter().any(|prefix| found.starts_with(prefix))))
    }

    fn walk(&mut self, class: &str, scope: Rc<Scope>, handler: &str, depth: usize) {
        let enumeration = self
            .classes
            .class(class)
            .is_some_and(|found| found.access & ACC_ENUM != 0);
        if enumeration || depth > DEPTH || !self.visited.insert(format!("{class}{}", describe(&scope, 0))) {
            return;
        }
        if POLYMORPHIC.iter().any(|marker| self.classes.annotated(class, marker)) {
            let mut subtypes: Vec<String> = self
                .classes
                .main
                .keys()
                .filter(|other| *other != class && self.classes.assignable(other, class))
                .cloned()
                .collect();
            subtypes.sort_by(|a, b| utf16_order(a, b));
            for subtype in subtypes {
                self.walk(&subtype, Rc::default(), handler, depth + 1);
            }
        }
        let (mut current, mut bound) = (class.to_string(), scope);
        let mut walked = HashSet::new();
        while self.project(&current) && walked.insert(current.clone()) {
            self.members(&current, &bound, handler, depth);
            let Some(superclass) = self.classes.supertypes(&current).0 else {
                return;
            };
            bound = self.types.supertype_scope(&superclass, &bound);
            current = self.classes.erasure(&superclass);
        }
    }

    fn members(&mut self, owner: &str, scope: &Rc<Scope>, handler: &str, depth: usize) {
        let Some(class) = self.classes.class(owner) else { return };
        let mut fields: Vec<&CompiledField> = class.fields.iter().collect();
        fields.sort_by(|a, b| utf16_order(&a.name, &b.name));
        for field in fields {
            if !is_bound_field(self.classes, owner, class, field) {
                continue;
            }
            let ty = self.classes.field_ty(owner, field);
            if collects_unknown(&field.annotation_values) {
                self.record(owner, &field.name, "any-setter", handler);
            } else if self.types.is_untyped(&ty, scope) {
                self.record(owner, &field.name, "field", handler);
            }
            for (class, bound) in self.held_types(&ty, scope) {
                self.walk(&class, bound, handler, depth + 1);
            }
        }
        for method in sorted_methods(self.classes, owner, class) {
            if method.access & ACC_SYNTHETIC == 0 && collects_unknown(&method.annotation_values) {
                self.record(owner, &method.name, "any-setter", handler);
            }
        }
    }

    fn record(&mut self, owner: &str, member: &str, kind: &str, handler: &str) {
        let shown = owner.rsplit('.').next().unwrap_or(owner).replace('$', ".");
        let detail = format!("{shown}.{member}:{kind}:{handler}");
        self.found
            .entry(format!("{owner}#{member}"))
            .or_insert_with(|| (owner.to_string(), detail));
    }
}
