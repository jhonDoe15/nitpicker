//! `Contracts.java`: rule `contract-infrastructure-type`. The public methods of a public class (its contract) do not
//! name persistence or transport types, unless another rule covers them already. A class faces as a controller, a
//! service, a feature's top package or any other package; framework-owned classes (repositories, configuration,
//! web-layer helpers, infrastructure packages) are left out.
mod infrastructure;
mod methods;

use super::layers::{RESPONSE_ENTITY, Roles};
use super::signature::{self, JType};
use super::web::outbound::{Outbound, Sends};
use super::world::{self, ACC_STATIC, Place};
use super::{CONFIGURATION, Classes, Report, is_generated, layout, package_of};
use crate::java::spring_arch::web::types::simple_name;
use crate::java::types::compiled::{ACC_PUBLIC, CompiledClass, CompiledMethod};
use infrastructure::TRANSPORT;
use std::collections::HashSet;

const RULE: &str = "contract-infrastructure-type";
const SERVICE: &str = "service";
const CONTROLLER: &str = "controller";
const FEATURE: &str = "feature";
const PACKAGE: &str = "package";
const RESOURCE_ANNOTATIONS: &[&str] = &[
    "jakarta.ws.rs.Path",
    "javax.ws.rs.Path",
    "io.micronaut.http.annotation.Controller",
];
const CLIENT_SUFFIX: &str = "Client";
const INFRASTRUCTURE_NAMES: &[&str] = &[
    "adapter",
    "adapters",
    "infrastructure",
    "infra",
    "persistence",
    "repository",
    "repositories",
    "db",
    "database",
    "dependencies",
    "deps",
    "config",
    "configuration",
    "security",
];

struct Contracts<'a> {
    classes: &'a Classes,
    root: Option<&'a str>,
    roles: &'a Roles,
    outbound: Outbound,
}

pub fn check(root: Option<&str>, roles: &Roles, report: &mut Report) {
    let classes = report.classes;
    let contracts = Contracts {
        classes,
        root,
        roles,
        outbound: Outbound::default(),
    };
    for (name, class) in &classes.main {
        let Some(face) = contracts.face_of(name, class) else {
            continue;
        };
        for method in methods::of(classes, name, class) {
            for leak in contracts.leaks(face, name, method) {
                report.add(RULE, name, &leak);
            }
        }
    }
}

impl Contracts<'_> {
    /// The findings of a method: the infrastructure types among those of its signature.
    fn leaks(&self, face: &str, name: &str, method: &CompiledMethod) -> Vec<String> {
        let owner = self.classes.owner(name);
        let label = if name == owner {
            method.name.clone()
        } else {
            format!("{}.{}", simple_name(self.classes, name), method.name)
        };
        let handler = self.takes_request_first(method) || simple_name(self.classes, owner).ends_with(CLIENT_SUFFIX);
        let mut leaks = Vec::new();
        for leaked in self.signature_types(name, method) {
            let Some(kind) = infrastructure::kind_of(self.classes, self.roles, &leaked) else {
                continue;
            };
            let client_entity = matches!(&*leaked, RESPONSE_ENTITY | "org.springframework.http.HttpEntity")
                && self.outbound.has(self.classes, name, method, entity_kind(&leaked));
            let excused = client_entity || (handler && kind == TRANSPORT);
            if !excused && !self.covered_elsewhere(face, kind, owner, &leaked) {
                leaks.push(format!("{face}|{kind}|{label}:{leaked}"));
            }
        }
        leaks
    }

    fn covered_elsewhere(&self, face: &str, kind: &str, owner: &str, leaked: &str) -> bool {
        if face == CONTROLLER {
            return kind == TRANSPORT
                || (self.roles.is_controller(self.classes, owner) && self.roles.is_data_access(self.classes, leaked));
        }
        face == SERVICE && (self.roles.is_web_layer(self.classes, leaked) || leaked == RESPONSE_ENTITY)
    }

    fn takes_request_first(&self, method: &CompiledMethod) -> bool {
        let first = signature::method(&method.descriptor).and_then(|found| found.arguments.into_iter().next());
        matches!(first, Some(JType::Class(name, _)) if infrastructure::is_request(self.classes, &name))
    }

    fn face_of(&self, name: &str, class: &CompiledClass) -> Option<&'static str> {
        let owner = self.classes.owner(name);
        let owner_class = self.classes.main.get(owner)?;
        if !is_public(class) || !is_public(owner_class) || is_generated(name) || self.framework_owned(owner) {
            return None;
        }
        if self.is_controller(owner) {
            return Some(CONTROLLER);
        }
        if self.roles.is_service(self.classes, owner) {
            return Some(SERVICE);
        }
        Some(
            if self
                .root
                .is_some_and(|root| directly_in_feature(package_of(name), root))
            {
                FEATURE
            } else {
                PACKAGE
            },
        )
    }

    fn is_controller(&self, owner: &str) -> bool {
        self.roles.is_controller(self.classes, owner)
            || RESOURCE_ANNOTATIONS
                .iter()
                .any(|annotation| self.classes.meta_annotated(owner, annotation))
    }

    fn framework_owned(&self, owner: &str) -> bool {
        self.roles.is_repository(self.classes, owner)
            || self.classes.meta_annotated(owner, CONFIGURATION)
            || (self.roles.is_web_layer(self.classes, owner) && !self.roles.is_controller(self.classes, owner))
            || package_of(owner)
                .split('.')
                .any(|segment| INFRASTRUCTURE_NAMES.contains(&segment))
    }

    /// The raw types the return type involves and, unless the method is a factory, those of the parameters.
    fn signature_types(&self, name: &str, method: &CompiledMethod) -> Vec<String> {
        let (parameters, arguments, returns) = world::method_types(method);
        let place = Place {
            classes: self.classes,
            owner: name,
            parameters: &parameters,
        };
        let mut types = world::involved(&place, &returns);
        if !self.is_factory(name, method) {
            types.extend(arguments.iter().flat_map(|argument| world::involved(&place, argument)));
        }
        let mut seen = HashSet::new();
        types.retain(|found| seen.insert(found.clone()));
        types
    }

    /// A static method, or one of a Kotlin companion, returning its own class or a class of the run with a contract.
    fn is_factory(&self, name: &str, method: &CompiledMethod) -> bool {
        let entry = method.access & ACC_STATIC != 0 || self.is_companion(name);
        let returned = signature::method(&method.descriptor).map(|found| found.returns);
        let Some(JType::Class(returned, _)) = returned.filter(|_| entry) else {
            return false;
        };
        let Some(returned_class) = self.classes.main.get(&returned) else {
            return false;
        };
        returned == self.classes.owner(name) || !methods::of(self.classes, &returned, returned_class).is_empty()
    }

    /// A class whose enclosing class holds an instance of it in a static field.
    fn is_companion(&self, name: &str) -> bool {
        let class = self.classes.main.get(name);
        let outer = class.and_then(|class| class.outer.as_deref());
        let Some(outer) = outer.and_then(|outer| self.classes.class(outer)) else {
            return false;
        };
        outer.fields.iter().any(|field| {
            field.access & ACC_STATIC != 0
                && matches!(signature::field(&field.descriptor), Some(JType::Class(held, _)) if held == name)
        })
    }
}

/// A `ResponseEntity` is what a client returns; an `HttpEntity` may be the body of any request.
fn entity_kind(leaked: &str) -> Sends {
    if leaked == RESPONSE_ENTITY {
        Sends::Entity
    } else {
        Sends::Request
    }
}

/// ArchUnit's modifiers of a class: a nested class has those of its `InnerClasses` entry.
fn is_public(class: &CompiledClass) -> bool {
    class.nested.unwrap_or(class.access) & ACC_PUBLIC != 0
}

fn directly_in_feature(package: &str, root: &str) -> bool {
    package
        .strip_prefix(root)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(|rest| !rest.contains('.') && layout::is_feature(rest))
}
