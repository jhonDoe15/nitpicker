//! `web/UnmappedExceptions.java`, rule `spring-unmapped-exception`: a route of a controller throws (directly or
//! through up to four calls into project code) a project exception no `@ExceptionHandler` of the controller or of
//! an advice maps and no `@ResponseStatus` marks. Nothing is reported when the project has its own exception
//! resolver. Of two paths to one exception ArchUnit keeps the one it meets first in its call order, which follows
//! hash sets; this port goes through calls in code order.
mod paths;

use super::super::layers::Roles;
use super::super::world::listed_classes;
use super::super::{Classes, Report, utf16_order};
use super::bodies::{declared_methods, full_name, raw_parameters};
use super::code::{Code, Key};
use crate::java::types::compiled::CompiledMethod;
use std::collections::HashSet;

const RULE: &str = "spring-unmapped-exception";
const MAPPING: &str = "org.springframework.web.bind.annotation.RequestMapping";
const HANDLER: &str = "org.springframework.web.bind.annotation.ExceptionHandler";
const ADVICE: &str = "org.springframework.web.bind.annotation.ControllerAdvice";
const RESPONSE_STATUS: &str = "org.springframework.web.bind.annotation.ResponseStatus";
const RESOLVERS: [&str; 2] = [
    "org.springframework.web.servlet.HandlerExceptionResolver",
    "org.springframework.web.server.WebExceptionHandler",
];
const CATCH_ALL: [&str; 3] = [
    "java.lang.Throwable",
    "java.lang.Exception",
    "java.lang.RuntimeException",
];
const THROWABLE: &str = "java.lang.Throwable";
const ACC_BRIDGE: u16 = 0x0040;
const ACC_SYNTHETIC: u16 = 0x1000;

struct Unmapped<'a> {
    classes: &'a Classes,
    code: Code,
}

pub fn check(roles: &Roles, report: &mut Report) {
    let classes = report.classes;
    let resolved = |name: &String| RESOLVERS.iter().any(|resolver| classes.assignable(name, resolver));
    if classes.main.keys().any(resolved) {
        return;
    }
    let rule = Unmapped {
        classes,
        code: Code::read(classes),
    };
    let advices = classes.main.keys().filter(|name| classes.meta_annotated(name, ADVICE));
    let global: HashSet<String> = advices.flat_map(|name| rule.handled(name)).collect();
    for controller in roles.controllers(classes) {
        let mut handled = rule.handled(controller);
        handled.extend(global.iter().cloned());
        for detail in rule.unmapped(controller, &handled) {
            report.add(RULE, controller, &detail);
        }
    }
}

/// `UnmappedExceptions.label`: the class name after its package, nested names joined by `.`.
fn label(class: &str) -> String {
    class.rsplit('.').next().unwrap_or(class).replace('$', ".")
}

impl Unmapped<'_> {
    /// Each exception a route of the controller throws that nothing handles, with the path to where it is thrown.
    fn unmapped(&self, controller: &str, handled: &HashSet<String>) -> Vec<String> {
        let mut found = Vec::new();
        for route in self.routes(controller) {
            let thrown = self.thrown(&route).into_iter();
            let unmapped = thrown.filter(|(raised, _)| !self.is_mapped(raised, handled));
            found.extend(unmapped.map(|(raised, path)| format!("{}:{}:{path}", route.1, label(&raised))));
        }
        found
    }

    fn project(&self, class: &str) -> bool {
        self.classes.main.contains_key(class)
    }

    /// ArchUnit's `getClassHierarchy`: the class and its superclasses; a class missing from the class path ends it.
    fn hierarchy(&self, class: &str) -> Vec<String> {
        let mut found = vec![class.to_string()];
        while let Some(superclass) = self.classes.raw_superclass(found.last().expect("class")) {
            if found.contains(&superclass) {
                break;
            }
            found.push(superclass);
        }
        found
    }

    /// ArchUnit's `getAllRawInterfaces`.
    fn all_interfaces(&self, class: &str, out: &mut Vec<String>, expanded: &mut HashSet<String>) {
        let Some(found) = self.classes.class(class) else { return };
        if !expanded.insert(class.to_string()) {
            return;
        }
        for interface in &found.interfaces {
            if !out.contains(interface) {
                out.push(interface.clone());
            }
            self.all_interfaces(interface, out, expanded);
        }
        if let Some(superclass) = self.classes.raw_superclass(class) {
            self.all_interfaces(&superclass, out, expanded);
        }
    }

    fn methods_of(&self, class: &str) -> Vec<(String, &CompiledMethod)> {
        self.classes.class(class).map_or_else(Vec::new, |found| {
            declared_methods(found)
                .map(|method| (class.to_string(), method))
                .collect()
        })
    }

    /// The exceptions the `@ExceptionHandler` methods of a class and its supertypes handle.
    fn handled(&self, class: &str) -> HashSet<String> {
        let mut types = self.hierarchy(class);
        self.all_interfaces(class, &mut types, &mut HashSet::new());
        let mut found = HashSet::new();
        for (owner, method) in types.iter().flat_map(|owner| self.methods_of(owner)) {
            for name in self.handled_by(method) {
                if CATCH_ALL.contains(&name.as_str()) {
                    found.extend(self.tested_in(&owner));
                } else {
                    found.insert(name);
                }
            }
        }
        found
    }

    /// What an `@ExceptionHandler` lists, else the exceptions it takes as arguments.
    fn handled_by(&self, method: &CompiledMethod) -> Vec<String> {
        let Some(annotation) = method.annotation_values.iter().find(|found| found.name == HANDLER) else {
            return Vec::new();
        };
        let listed: Vec<String> = listed_classes(annotation).cloned().collect();
        if !listed.is_empty() {
            return listed;
        }
        raw_parameters(self.classes, &method.descriptor)
            .into_iter()
            .filter(|raw| self.classes.assignable(raw, THROWABLE))
            .collect()
    }

    /// The classes that the methods of a class ask for with `instanceof`.
    fn tested_in(&self, owner: &str) -> Vec<String> {
        self.methods_of(owner)
            .into_iter()
            .filter_map(|(owner, helper)| self.code.unit(&(owner, helper.name.clone(), helper.descriptor.clone())))
            .flat_map(|unit| unit.instanceof.iter().cloned())
            .collect()
    }

    fn routes(&self, controller: &str) -> Vec<Key> {
        let mut found = Vec::new();
        for owner in self.hierarchy(controller) {
            if !self.project(&owner) {
                break;
            }
            let mut routes: Vec<(String, Key)> = self
                .methods_of(&owner)
                .into_iter()
                .filter(|(_, method)| self.is_route(controller, method))
                .map(|(owner, method)| {
                    (
                        full_name(self.classes, &owner, method),
                        (owner, method.name.clone(), method.descriptor.clone()),
                    )
                })
                .collect();
            routes.sort_by(|a, b| utf16_order(&a.0, &b.0));
            found.extend(routes.into_iter().map(|(_, key)| key));
        }
        found
    }

    /// ArchUnit's `tryGetMethod`: the declared method with the name and raw parameter types, not synthetic if one is not.
    fn try_get_method(&self, owner: &str, name: &str, parameters: &[String]) -> Option<(String, &CompiledMethod)> {
        let mut matching: Vec<(String, &CompiledMethod)> = self
            .methods_of(owner)
            .into_iter()
            .filter(|(_, method)| method.name == name && raw_parameters(self.classes, &method.descriptor) == parameters)
            .collect();
        matching.sort_by(|a, b| {
            let synthetic = |method: &CompiledMethod| method.access & ACC_SYNTHETIC != 0;
            synthetic(a.1)
                .cmp(&synthetic(b.1))
                .then_with(|| utf16_order(&full_name(self.classes, &a.0, a.1), &full_name(self.classes, &b.0, b.1)))
        });
        matching.into_iter().next()
    }

    fn is_route(&self, controller: &str, method: &CompiledMethod) -> bool {
        if method.access & (ACC_SYNTHETIC | ACC_BRIDGE) != 0 {
            return false;
        }
        let parameters = raw_parameters(self.classes, &method.descriptor);
        let mut types = self.hierarchy(controller);
        self.all_interfaces(controller, &mut types, &mut HashSet::new());
        types
            .iter()
            .filter_map(|owner| self.try_get_method(owner, &method.name, &parameters))
            .any(|(_, found)| self.classes.meta_in(&found.annotations, MAPPING))
    }

    fn is_mapped(&self, raised: &str, handled: &HashSet<String>) -> bool {
        self.hierarchy(raised).iter().any(|class| {
            handled.contains(class)
                || self.classes.meta_annotated(class, RESPONSE_STATUS)
                || (!self.project(class) && !class.starts_with("java."))
        })
    }
}
