//! `web/UnmappedExceptions.java`, rule `spring-unmapped-exception`: a route of a controller throws (directly or
//! through up to four calls into project code) a project exception no `@ExceptionHandler` of the controller or of
//! an advice maps and no `@ResponseStatus` marks. Nothing is reported when the project has its own exception
//! resolver. Of two paths to one exception ArchUnit keeps the one it meets first in its call order, which follows
//! hash sets; this port goes through calls in code order.
use super::super::layers::Roles;
use super::super::{Classes, Found, add, utf16_order};
use super::bodies::{declared_methods, full_name, raw_parameters};
use super::code::{Access, Code, Key};
use crate::java::types::compiled::{CompiledMethod, Value};
use std::collections::{HashSet, VecDeque};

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
const CONSTRUCTOR: &str = "<init>";
const DEPTH: usize = 4;
const MAX_UNITS: usize = 200;
const ACC_STATIC: u16 = 0x0008;
const ACC_BRIDGE: u16 = 0x0040;
const ACC_ABSTRACT: u16 = 0x0400;
const ACC_SYNTHETIC: u16 = 0x1000;

struct Unmapped<'a> {
    classes: &'a Classes,
    code: Code,
}

pub fn check(classes: &Classes, roles: &Roles, sink: &mut Vec<Found>) {
    if classes
        .main
        .keys()
        .any(|name| RESOLVERS.iter().any(|resolver| classes.assignable(name, resolver)))
    {
        return;
    }
    let rule = Unmapped {
        classes,
        code: Code::read(classes),
    };
    let mut global = HashSet::new();
    for name in classes.main.keys().filter(|name| classes.meta_annotated(name, ADVICE)) {
        rule.handled(name, &mut global);
    }
    let mut controllers: Vec<&String> = classes
        .main
        .keys()
        .filter(|name| roles.is_controller(classes, name))
        .collect();
    controllers.sort_by(|a, b| utf16_order(a, b));
    for controller in controllers {
        let mut local = global.clone();
        rule.handled(controller, &mut local);
        for route in rule.routes(controller) {
            for (raised, path) in rule.thrown(&route) {
                if !rule.is_mapped(&raised, &local) {
                    add(
                        sink,
                        classes,
                        RULE,
                        controller,
                        &format!("{}:{}:{path}", route.1, label(&raised)),
                    );
                }
            }
        }
    }
}

/// `UnmappedExceptions.label`: the class name after its package, nested names joined by `.`.
fn label(class: &str) -> String {
    class.rsplit('.').next().unwrap_or(class).replace('$', ".")
}

impl Unmapped<'_> {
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
    fn all_interfaces(&self, class: &str, out: &mut Vec<String>, depth: usize) {
        let Some(found) = self.classes.class(class) else { return };
        if depth > 64 {
            return;
        }
        for interface in &found.interfaces {
            if !out.contains(interface) {
                out.push(interface.clone());
            }
            self.all_interfaces(interface, out, depth + 1);
        }
        if let Some(superclass) = self.classes.raw_superclass(class) {
            self.all_interfaces(&superclass, out, depth + 1);
        }
    }

    fn methods_of(&self, class: &str) -> Vec<(String, &CompiledMethod)> {
        self.classes.class(class).map_or_else(Vec::new, |found| {
            declared_methods(found)
                .map(|method| (class.to_string(), method))
                .collect()
        })
    }

    fn handled(&self, class: &str, sink: &mut HashSet<String>) {
        let mut types = self.hierarchy(class);
        self.all_interfaces(class, &mut types, 0);
        for (owner, method) in types.iter().flat_map(|owner| self.methods_of(owner)) {
            let Some(annotation) = method.annotation_values.iter().find(|found| found.name == HANDLER) else {
                continue;
            };
            let mut handled: Vec<String> = match annotation.elements.iter().find(|(name, _)| name == "value") {
                Some((_, Value::Array(values))) => values
                    .iter()
                    .filter_map(|value| {
                        if let Value::Class(name) = value {
                            Some(name.clone())
                        } else {
                            None
                        }
                    })
                    .collect(),
                _ => Vec::new(),
            };
            if handled.is_empty() {
                handled = raw_parameters(self.classes, &method.descriptor)
                    .into_iter()
                    .filter(|raw| self.classes.assignable(raw, THROWABLE))
                    .collect();
            }
            for name in handled {
                if CATCH_ALL.contains(&name.as_str()) {
                    for (_, helper) in self.methods_of(&owner) {
                        let key = (owner.clone(), helper.name.clone(), helper.descriptor.clone());
                        sink.extend(
                            self.code
                                .unit(&key)
                                .into_iter()
                                .flat_map(|unit| unit.instanceof.iter().cloned()),
                        );
                    }
                } else {
                    sink.insert(name);
                }
            }
        }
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
        self.all_interfaces(controller, &mut types, 0);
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

struct Step {
    unit: Key,
    path: Vec<String>,
    depth: usize,
}

impl Unmapped<'_> {
    fn access_of(&self, unit: &Key) -> u16 {
        let class = self.classes.class(&unit.0);
        class
            .and_then(|found| {
                found
                    .methods
                    .iter()
                    .find(|method| method.name == unit.1 && method.descriptor == unit.2)
            })
            .map_or(0, |method| method.access)
    }

    fn into(&self, step: &Step, callee: Key) -> Step {
        if self.access_of(&callee) & (ACC_SYNTHETIC | ACC_BRIDGE) != 0 {
            return Step {
                unit: callee,
                path: step.path.clone(),
                depth: step.depth,
            };
        }
        let mut path = step.path.clone();
        path.push(if callee.1 == CONSTRUCTOR {
            format!("new {}", label(&callee.0))
        } else {
            format!("{}.{}", label(&callee.0), callee.1)
        });
        Step {
            unit: callee,
            path,
            depth: step.depth + 1,
        }
    }

    /// The project exceptions a route throws, each with the first call path that reaches it.
    fn thrown(&self, route: &Key) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = Vec::new();
        let mut seen = HashSet::from([route.clone()]);
        let mut pending = VecDeque::from([Step {
            unit: route.clone(),
            path: Vec::new(),
            depth: 0,
        }]);
        while seen.len() <= MAX_UNITS {
            let Some(step) = pending.pop_front() else { break };
            for raised in self.raised_in(&step.unit) {
                if !found.iter().any(|(known, _)| *known == raised) {
                    found.push((raised, step.path.join(",")));
                }
            }
            if step.depth < DEPTH {
                for callee in self.callees(&step.unit) {
                    if seen.insert(callee.clone()) {
                        pending.push_back(self.into(&step, callee));
                    }
                }
            }
        }
        found
    }

    fn is_thrown(&self, unit: &Key, call: &Access) -> bool {
        call.open && self.code.is_throw_site(&unit.0, &call.owner, call.line).unwrap_or(true)
    }

    fn raised_in(&self, unit: &Key) -> Vec<String> {
        let Some(code) = self.code.unit(unit) else {
            return Vec::new();
        };
        let built = code
            .constructor_calls
            .iter()
            .filter(|call| self.is_thrown(unit, call))
            .chain(&code.constructor_references);
        built
            .map(|call| call.owner.clone())
            .filter(|owner| self.project(owner) && self.classes.assignable(owner, THROWABLE))
            .collect()
    }

    fn callees(&self, unit: &Key) -> Vec<Key> {
        let Some(code) = self.code.unit(unit) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for target in code
            .method_calls
            .iter()
            .filter(|call| call.open)
            .chain(&code.method_references)
        {
            found.extend(self.implementations(target));
        }
        for call in code.constructor_calls.iter().filter(|call| call.open) {
            if self.project(&call.owner) && !self.classes.assignable(&call.owner, THROWABLE) {
                let constructors = self
                    .classes
                    .class(&call.owner)
                    .into_iter()
                    .flat_map(|class| &class.methods);
                found.extend(
                    constructors
                        .filter(|method| method.name == CONSTRUCTOR && method.descriptor == call.descriptor)
                        .take(1)
                        .map(|method| (call.owner.clone(), method.name.clone(), method.descriptor.clone())),
                );
            }
        }
        found
    }

    fn implementations(&self, target: &Access) -> Vec<Key> {
        if !self.project(&target.owner) {
            return Vec::new();
        }
        let shown = raw_parameters(self.classes, &target.descriptor);
        let mut found: Vec<(String, &CompiledMethod)> = self
            .resolve(&target.owner, &target.name, &target.descriptor)
            .into_iter()
            .collect();
        let mut subclasses: Vec<&String> = self
            .classes
            .main
            .keys()
            .filter(|other| **other != target.owner && self.classes.assignable(other, &target.owner))
            .collect();
        subclasses.sort_by(|a, b| utf16_order(a, b));
        found.extend(
            subclasses
                .into_iter()
                .filter_map(|subclass| self.try_get_method(subclass, &target.name, &shown)),
        );
        found
            .into_iter()
            .filter(|(owner, method)| self.project(owner) && method.access & ACC_ABSTRACT == 0)
            .map(|(owner, method)| (owner, method.name.clone(), method.descriptor.clone()))
            .collect()
    }

    /// ArchUnit's `MethodCallTarget.resolveMember`: the class's own method with the name and descriptor, else the most
    /// specific one up the superclasses and interfaces (an interface's static methods are not inherited).
    fn resolve(&self, owner: &str, name: &str, descriptor: &str) -> Option<(String, &CompiledMethod)> {
        let matching = |class: &str, statics: bool| -> Vec<(String, &CompiledMethod)> {
            self.methods_of(class)
                .into_iter()
                .filter(|(_, method)| {
                    method.name == name
                        && method.descriptor == descriptor
                        && (statics || method.access & ACC_STATIC == 0)
                })
                .collect()
        };
        let mut found = matching(owner, true);
        if found.is_empty() {
            self.search(owner, &matching, &mut found, 0);
        }
        let mut result: Option<(String, &CompiledMethod)> = None;
        for candidate in found {
            if result
                .as_ref()
                .is_none_or(|(known, _)| self.classes.assignable(&candidate.0, known))
            {
                result = Some(candidate);
            }
        }
        result
    }

    fn search<'b>(
        &'b self,
        class: &str,
        matching: &dyn Fn(&str, bool) -> Vec<(String, &'b CompiledMethod)>,
        found: &mut Vec<(String, &'b CompiledMethod)>,
        depth: usize,
    ) {
        let Some(read) = self.classes.class(class).filter(|_| depth <= 64) else {
            return;
        };
        let superclass = self.classes.raw_superclass(class);
        for (supertype, statics) in superclass
            .iter()
            .map(|name| (name, true))
            .chain(read.interfaces.iter().map(|name| (name, false)))
        {
            found.extend(matching(supertype, statics));
            self.search(supertype, matching, found, depth + 1);
        }
    }
}
