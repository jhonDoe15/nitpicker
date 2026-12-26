//! `Layers.java`: controllers, services and repositories keep to their layer. Rules `spring-controller-repository`,
//! `spring-controller-controller`, `spring-controller-entity`, `spring-service-web` and `spring-repository-service`.
mod roles;

use super::signature::JType;
use super::web::outbound::{Sends, outbound};
use super::world::{self, ACC_SYNTHETIC, Place};
use super::{Classes, Report};
use crate::java::types::compiled::{CompiledClass, CompiledMethod};
pub(super) use roles::Roles;
use std::collections::HashSet;

const CONTROLLER_REPOSITORY: &str = "spring-controller-repository";
const CONTROLLER_ENTITY: &str = "spring-controller-entity";
const SERVICE_WEB: &str = "spring-service-web";
const CONTROLLER_CONTROLLER: &str = "spring-controller-controller";
const REPOSITORY_SERVICE: &str = "spring-repository-service";
const CLASS_LITERAL: &str = "java.lang.Class";
pub(super) const RESPONSE_ENTITY: &str = "org.springframework.http.ResponseEntity";
const HANDLER_ANNOTATIONS: &[&str] = &[
    "org.springframework.web.bind.annotation.RequestMapping",
    "org.springframework.web.bind.annotation.ModelAttribute",
];

pub fn check(roles: &Roles, report: &mut Report) {
    let classes = report.classes;
    for (name, class) in &classes.main {
        let layer = Layered {
            roles,
            name,
            class,
            owner: classes.owner(name),
        };
        if roles.is_controller(classes, layer.owner) {
            layer.check_controller(report);
        }
        let repository = roles.is_repository(classes, layer.owner);
        if repository || roles.is_service(classes, layer.owner) {
            layer.check_web_use(report);
        }
        if repository {
            layer.check_repository(report);
        }
    }
}

/// A class of the run, checked for the layer its outermost class is in.
struct Layered<'a> {
    roles: &'a Roles,
    name: &'a str,
    class: &'a CompiledClass,
    owner: &'a str,
}

impl Layered<'_> {
    fn check_controller(&self, report: &mut Report) {
        let classes = report.classes;
        for target in &self.class.references {
            if self.roles.is_data_access(classes, target) {
                report.add(CONTROLLER_REPOSITORY, self.name, target);
            }
        }
        for target in held_types(classes, self.name, self.class) {
            if self.roles.is_controller(classes, &target) && classes.outermost(&target) != self.owner {
                report.add(CONTROLLER_CONTROLLER, self.name, &target);
            }
        }
        for holder in hierarchy(classes, self.name) {
            entity_in_signature(self.name, &holder, report);
        }
    }

    fn check_web_use(&self, report: &mut Report) {
        let classes = report.classes;
        for target in &self.class.references {
            if self.roles.is_web_layer(classes, target) && classes.outermost(target) != self.owner {
                report.add(SERVICE_WEB, self.name, target);
            }
        }
        let own = own_signature_types(classes, self.name, self.class);
        if own.iter().any(|found| found == RESPONSE_ENTITY) {
            report.add(SERVICE_WEB, self.name, RESPONSE_ENTITY);
        }
    }

    fn check_repository(&self, report: &mut Report) {
        let classes = report.classes;
        let held = held_types(classes, self.name, self.class);
        let receivers = world::code_units(self.class)
            .flat_map(|method| method.calls.iter().chain(&method.handles))
            .filter(|call| !call.is_static && call.name != "<init>")
            .map(|call| &call.owner);
        for target in held.iter().chain(receivers) {
            if self.roles.is_service(classes, target) && classes.outermost(target) != self.owner {
                report.add(REPOSITORY_SERVICE, self.name, target);
            }
        }
    }
}

/// The classes a class holds: its field types, the parameter types of its code units (synthetic members left out)
/// and the classes it constructs.
fn held_types(classes: &Classes, name: &str, class: &CompiledClass) -> Vec<String> {
    let mut types = Vec::new();
    for field in class.fields.iter().filter(|field| field.access & ACC_SYNTHETIC == 0) {
        collect(&at_class(classes, name), &world::field_type(field), &mut types);
    }
    for method in world::code_units(class).filter(|method| method.access & ACC_SYNTHETIC == 0) {
        let (parameters, arguments, _) = world::method_types(method);
        let place = Place {
            classes,
            owner: name,
            parameters: &parameters,
        };
        for argument in &arguments {
            collect(&place, argument, &mut types);
        }
    }
    let calls = world::code_units(class).flat_map(|method| method.calls.iter().chain(&method.handles));
    types.extend(
        calls
            .filter(|call| call.name == "<init>")
            .map(|call| call.owner.clone()),
    );
    types
}

fn at_class<'a>(classes: &'a Classes, name: &'a str) -> Place<'a> {
    Place {
        classes,
        owner: name,
        parameters: &[],
    }
}

/// `Layers.collectTypes`: a parameterized type and its arguments (not those of `Class`), a wildcard's bounds, and
/// the erased base class of anything else.
fn collect(place: &Place, kind: &JType, out: &mut Vec<String>) {
    match kind {
        JType::Class(name, arguments) => {
            out.push(name.clone());
            for argument in arguments.iter().filter(|_| name != CLASS_LITERAL) {
                collect(place, argument, out);
            }
        }
        JType::Wildcard(upper, lower) => {
            for bound in upper.iter().chain(lower) {
                collect(place, bound, out);
            }
        }
        other => out.extend(erased_base(place, other, &mut HashSet::new())),
    }
}

/// The base class of a type's erasure; a type variable erases to its first bound.
fn erased_base(place: &Place, kind: &JType, seen: &mut HashSet<String>) -> Option<String> {
    match kind {
        JType::Class(name, _) => Some(name.clone()),
        JType::Array(component) => erased_base(place, component, seen),
        JType::Variable(name) if seen.insert(name.clone()) => {
            let bounds = place.classes.bounds(place.owner, place.parameters, name);
            erased_base(place, &bounds.into_iter().next()?, seen)
        }
        _ => None,
    }
}

fn signature_types(classes: &Classes, owner: &str, method: &CompiledMethod) -> Vec<String> {
    let (parameters, arguments, returns) = world::method_types(method);
    let place = Place {
        classes,
        owner,
        parameters: &parameters,
    };
    std::iter::once(&returns)
        .chain(&arguments)
        .flat_map(|kind| world::involved(&place, kind))
        .collect()
}

/// The types in the class's own signatures, without those of the methods that take part in an outbound call. The
/// fields of a class that makes such a call are left out too.
fn own_signature_types(classes: &Classes, name: &str, class: &CompiledClass) -> Vec<String> {
    let mut types = Vec::new();
    let sent = outbound(classes, name, class, Sends::Entity);
    for field in class.fields.iter().filter(|_| sent.is_empty()) {
        types.extend(world::involved(&at_class(classes, name), &world::field_type(field)));
    }
    let own = world::code_units(class).filter(|method| method.access & ACC_SYNTHETIC == 0);
    for method in own.filter(|method| !sent.iter().any(|found| std::ptr::eq(*found, *method))) {
        types.extend(signature_types(classes, name, method));
    }
    types
}

/// Handler methods of a class or interface that a controller is or inherits from whose signature names an entity.
fn entity_in_signature(controller: &str, holder: &str, report: &mut Report) {
    let classes = report.classes;
    let methods = classes.class(holder).into_iter().flat_map(world::methods);
    for method in methods.filter(|method| is_handler(classes, method)) {
        let types = signature_types(classes, holder, method);
        for entity in types.iter().filter(|found| classes.is_entity(found)) {
            report.add(CONTROLLER_ENTITY, controller, &format!("{}:{entity}", method.name));
        }
    }
}

fn is_handler(classes: &Classes, method: &CompiledMethod) -> bool {
    HANDLER_ANNOTATIONS
        .iter()
        .any(|annotation| classes.meta_in(&method.annotations, annotation))
}

/// The class, its superclasses and all its interfaces.
fn hierarchy(classes: &Classes, name: &str) -> Vec<String> {
    let mut found = vec![name.to_string()];
    let mut pending = vec![name.to_string()];
    let mut seen: HashSet<String> = HashSet::from([name.to_string()]);
    while let Some(current) = pending.pop() {
        let Some(class) = classes.class(&current) else { continue };
        let above = class.superclass.iter().chain(&class.interfaces);
        for next in above.filter(|next| seen.insert((*next).clone())) {
            found.push(next.clone());
            pending.push(next.clone());
        }
    }
    found
}
