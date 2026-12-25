//! `Layers.java` and `Roles.java`: controllers, services and repositories keep to their layer. Rules `spring-controller-repository`,
//! `spring-controller-controller`, `spring-controller-entity`, `spring-service-web` and `spring-repository-service`.
use super::signature::{JType, Parameter};
use super::web::outbound::{Sends, outbound};
use super::world::{self, ACC_SYNTHETIC};
use super::{Classes, Found, add};
use crate::java::types::compiled::{CompiledClass, CompiledMethod};
use std::collections::{HashMap, HashSet};

const CONTROLLER_REPOSITORY: &str = "spring-controller-repository";
const CONTROLLER_ENTITY: &str = "spring-controller-entity";
const SERVICE_WEB: &str = "spring-service-web";
const CONTROLLER_CONTROLLER: &str = "spring-controller-controller";
const REPOSITORY_SERVICE: &str = "spring-repository-service";
const CLASS_LITERAL: &str = "java.lang.Class";
const REACTIVE_CLIENT: &str = "org.springframework.web.reactive.function.client.";
pub(super) const RESPONSE_ENTITY: &str = "org.springframework.http.ResponseEntity";
const HANDLER_ANNOTATIONS: &[&str] = &[
    "org.springframework.web.bind.annotation.RequestMapping",
    "org.springframework.web.bind.annotation.ModelAttribute",
];

const CONTROLLER: &str = "org.springframework.stereotype.Controller";
const ADVICE: &str = "org.springframework.web.bind.annotation.ControllerAdvice";
const SERVICE: &str = "org.springframework.stereotype.Service";
const REPOSITORY: &str = "org.springframework.stereotype.Repository";
const DATA_REPOSITORY: &str = "org.springframework.data.repository.Repository";
const REPOSITORY_DEFINITION: &str = "org.springframework.data.repository.RepositoryDefinition";
const WEB_PACKAGES: &[&str] = &[
    "jakarta.servlet.",
    "javax.servlet.",
    "org.springframework.web.bind.",
    "org.springframework.web.servlet.",
    "org.springframework.web.multipart.",
    "org.springframework.web.context.request.",
    "org.springframework.web.server.",
    "org.springframework.web.reactive.",
    "org.springframework.http.server.",
];
const DATA_ACCESS: &[&str] = &[
    "org.springframework.jdbc.core.JdbcOperations",
    "org.springframework.jdbc.core.namedparam.NamedParameterJdbcOperations",
    "org.springframework.jdbc.core.simple.JdbcClient",
    "org.springframework.jdbc.core.simple.SimpleJdbcInsertOperations",
    "org.springframework.r2dbc.core.DatabaseClient",
    "org.springframework.data.jdbc.core.JdbcAggregateOperations",
    "org.springframework.data.r2dbc.core.R2dbcEntityOperations",
    "org.springframework.data.mongodb.core.MongoOperations",
    "org.springframework.data.mongodb.core.ReactiveMongoOperations",
    "jakarta.persistence.EntityManager",
    "javax.persistence.EntityManager",
    "jakarta.persistence.EntityManagerFactory",
    "javax.persistence.EntityManagerFactory",
    "org.hibernate.Session",
    "javax.sql.DataSource",
];

/// `Roles.java`: which classes are controllers, services, repositories, data access and web layer. The project can
/// name more role markers in a file of `role=name` lines (`--roles`, ArchRules' `nitpicker.spring.roles`): a class
/// carries such a marker when it is meta-annotated with it or, being another class, assignable to it.
#[derive(Default)]
pub struct Roles {
    mapped: HashMap<String, Vec<String>>,
}

impl Roles {
    /// Reads the `role=name` lines of the file; a missing file maps nothing, as an empty property does.
    pub fn load(file: Option<&str>) -> Roles {
        let mut mapped: HashMap<String, Vec<String>> = HashMap::new();
        let text = file
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        for line in text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)) {
            if let Some((role, name)) = line.split_once('=').filter(|(role, _)| !role.is_empty()) {
                mapped.entry(role.to_string()).or_default().push(name.to_string());
            }
        }
        Roles { mapped }
    }

    fn mapped(&self, classes: &Classes, role: &str, name: &str) -> bool {
        self.mapped.get(role).is_some_and(|markers| {
            markers.iter().any(|marker| {
                classes.meta_annotated(name, marker) || (name != marker && classes.assignable(name, marker))
            })
        })
    }

    pub fn is_controller(&self, classes: &Classes, name: &str) -> bool {
        classes.meta_annotated(name, CONTROLLER) || self.mapped(classes, "controller", name)
    }

    pub fn is_service(&self, classes: &Classes, name: &str) -> bool {
        classes.meta_annotated(name, SERVICE) || self.mapped(classes, "service", name)
    }

    pub fn is_repository(&self, classes: &Classes, name: &str) -> bool {
        classes.meta_annotated(name, REPOSITORY)
            || classes.meta_annotated(name, REPOSITORY_DEFINITION)
            || classes.assignable(name, DATA_REPOSITORY)
            || self.mapped(classes, "repository", name)
    }

    pub fn is_data_access(&self, classes: &Classes, name: &str) -> bool {
        self.is_repository(classes, name) || DATA_ACCESS.iter().any(|kind| classes.assignable(name, kind))
    }

    pub fn is_web_layer(&self, classes: &Classes, name: &str) -> bool {
        self.is_controller(classes, name)
            || classes.meta_annotated(name, ADVICE)
            || (!name.starts_with(REACTIVE_CLIENT) && WEB_PACKAGES.iter().any(|package| name.starts_with(package)))
    }
}

pub fn check(classes: &Classes, roles: &Roles, sink: &mut Vec<Found>) {
    for (name, class) in &classes.main {
        let owner = classes.owner(name);
        if roles.is_controller(classes, owner) {
            for target in &class.references {
                if roles.is_data_access(classes, target) {
                    add(sink, classes, CONTROLLER_REPOSITORY, name, target);
                }
            }
            for target in held_types(classes, name, class) {
                if roles.is_controller(classes, &target) && classes.outermost(&target) != owner {
                    add(sink, classes, CONTROLLER_CONTROLLER, name, &target);
                }
            }
            entity_in_signature(classes, name, sink);
        }
        if roles.is_service(classes, owner) || roles.is_repository(classes, owner) {
            for target in &class.references {
                if roles.is_web_layer(classes, target) && classes.outermost(target) != owner {
                    add(sink, classes, SERVICE_WEB, name, target);
                }
            }
            if own_signature_types(classes, name, class)
                .iter()
                .any(|found| found == RESPONSE_ENTITY)
            {
                add(sink, classes, SERVICE_WEB, name, RESPONSE_ENTITY);
            }
        }
        if roles.is_repository(classes, owner) {
            let held = held_types(classes, name, class);
            let receivers = world::code_units(class)
                .flat_map(|method| method.calls.iter().chain(&method.handles))
                .filter(|call| !call.is_static && call.name != "<init>")
                .map(|call| &call.owner);
            for target in held.iter().chain(receivers) {
                if roles.is_service(classes, target) && classes.outermost(target) != owner {
                    add(sink, classes, REPOSITORY_SERVICE, name, target);
                }
            }
        }
    }
}

/// The classes a class holds: its field types, the parameter types of its code units (synthetic members left out)
/// and the classes it constructs.
fn held_types(classes: &Classes, name: &str, class: &CompiledClass) -> Vec<String> {
    let mut types = Vec::new();
    for field in class.fields.iter().filter(|field| field.access & ACC_SYNTHETIC == 0) {
        collect(classes, name, &[], &world::field_type(field), &mut types);
    }
    for method in world::code_units(class).filter(|method| method.access & ACC_SYNTHETIC == 0) {
        let (parameters, arguments, _) = world::method_types(method);
        for argument in &arguments {
            collect(classes, name, &parameters, argument, &mut types);
        }
    }
    for method in world::code_units(class) {
        types.extend(
            method
                .calls
                .iter()
                .chain(&method.handles)
                .filter(|call| call.name == "<init>")
                .map(|call| call.owner.clone()),
        );
    }
    types
}

/// `Layers.collectTypes`: a parameterized type and its arguments (not those of `Class`), a wildcard's bounds, and
/// the erased base class of anything else.
fn collect(classes: &Classes, owner: &str, method: &[Parameter], kind: &JType, out: &mut Vec<String>) {
    match kind {
        JType::Class(name, arguments) => {
            out.push(name.clone());
            if name != CLASS_LITERAL {
                for argument in arguments {
                    collect(classes, owner, method, argument, out);
                }
            }
        }
        JType::Wildcard(upper, lower) => {
            for bound in upper.iter().chain(lower) {
                collect(classes, owner, method, bound, out);
            }
        }
        other => out.extend(erased_base(classes, owner, method, other, &mut HashSet::new())),
    }
}

/// The base class of a type's erasure; a type variable erases to its first bound.
fn erased_base(
    classes: &Classes,
    owner: &str,
    method: &[Parameter],
    kind: &JType,
    seen: &mut HashSet<String>,
) -> Option<String> {
    match kind {
        JType::Class(name, _) => Some(name.clone()),
        JType::Array(component) => erased_base(classes, owner, method, component, seen),
        JType::Variable(name) if seen.insert(name.clone()) => {
            let first = classes.bounds(owner, method, name).into_iter().next()?;
            erased_base(classes, owner, method, &first, seen)
        }
        _ => None,
    }
}

fn signature_types(classes: &Classes, owner: &str, method: &CompiledMethod) -> Vec<String> {
    let (parameters, arguments, returns) = world::method_types(method);
    let mut types = Vec::new();
    for kind in std::iter::once(&returns).chain(&arguments) {
        world::involved(classes, owner, &parameters, kind, &mut types, &mut HashSet::new());
    }
    types
}

/// The types in the class's own signatures, without those of the methods that take part in an outbound call. The
/// fields of a class that makes such a call are left out too.
fn own_signature_types(classes: &Classes, name: &str, class: &CompiledClass) -> Vec<String> {
    let mut types = Vec::new();
    let sent = outbound(classes, name, class, Sends::Entity);
    for field in class.fields.iter().filter(|_| sent.is_empty()) {
        world::involved(
            classes,
            name,
            &[],
            &world::field_type(field),
            &mut types,
            &mut HashSet::new(),
        );
    }
    let own = world::code_units(class).filter(|method| method.access & ACC_SYNTHETIC == 0);
    for method in own.filter(|method| !sent.iter().any(|found| std::ptr::eq(*found, *method))) {
        types.extend(signature_types(classes, name, method));
    }
    types
}

/// Handler methods of the class and of every class and interface above it whose signature names an entity.
fn entity_in_signature(classes: &Classes, name: &str, sink: &mut Vec<Found>) {
    for holder in hierarchy(classes, name) {
        let Some(class) = classes.class(&holder) else { continue };
        for method in world::methods(class) {
            if !HANDLER_ANNOTATIONS
                .iter()
                .any(|annotation| classes.meta_in(&method.annotations, annotation))
            {
                continue;
            }
            for entity in signature_types(classes, &holder, method)
                .into_iter()
                .filter(|found| classes.is_entity(found))
            {
                add(
                    sink,
                    classes,
                    CONTROLLER_ENTITY,
                    name,
                    &format!("{}:{entity}", method.name),
                );
            }
        }
    }
}

/// The class, its superclasses and all its interfaces.
fn hierarchy(classes: &Classes, name: &str) -> Vec<String> {
    let mut found = vec![name.to_string()];
    let mut pending = vec![name.to_string()];
    let mut seen: HashSet<String> = HashSet::from([name.to_string()]);
    while let Some(current) = pending.pop() {
        let Some(class) = classes.class(&current) else { continue };
        for next in class.superclass.iter().chain(&class.interfaces) {
            if seen.insert(next.clone()) {
                found.push(next.clone());
                pending.push(next.clone());
            }
        }
    }
    found
}
