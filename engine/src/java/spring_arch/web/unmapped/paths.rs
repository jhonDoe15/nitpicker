//! The project exceptions a route throws, through up to four calls into project code.
use super::super::super::utf16_order;
use super::super::bodies::raw_parameters;
use super::super::code::{Access, Key};
use super::{ACC_BRIDGE, ACC_SYNTHETIC, THROWABLE, Unmapped, label};
use crate::java::types::compiled::CompiledMethod;
use std::collections::{HashSet, VecDeque};

const CONSTRUCTOR: &str = "<init>";
const DEPTH: usize = 4;
const MAX_UNITS: usize = 200;
const ACC_STATIC: u16 = 0x0008;
const ACC_ABSTRACT: u16 = 0x0400;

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
    pub fn thrown(&self, route: &Key) -> Vec<(String, String)> {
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
                let mut callees = self.callees(&step.unit);
                callees.retain(|callee| seen.insert(callee.clone()));
                pending.extend(callees.into_iter().map(|callee| self.into(&step, callee)));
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
        let called = code.method_calls.iter().filter(|call| call.open);
        let mut found: Vec<Key> = called
            .chain(&code.method_references)
            .flat_map(|target| self.implementations(target))
            .collect();
        let built = code.constructor_calls.iter().filter(|call| call.open);
        found.extend(built.filter_map(|call| self.constructor(call)));
        found
    }

    /// The constructor a call runs, unless it makes an exception or a class from outside the project.
    fn constructor(&self, call: &Access) -> Option<Key> {
        if !self.project(&call.owner) || self.classes.assignable(&call.owner, THROWABLE) {
            return None;
        }
        self.classes
            .class(&call.owner)?
            .methods
            .iter()
            .find(|method| method.name == CONSTRUCTOR && method.descriptor == call.descriptor)
            .map(|method| (call.owner.clone(), method.name.clone(), method.descriptor.clone()))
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
            self.search(owner, &matching, &mut found, &mut HashSet::new());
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
        searched: &mut HashSet<String>,
    ) {
        let Some(read) = self.classes.class(class) else {
            return;
        };
        let superclass = self.classes.raw_superclass(class);
        for (supertype, statics) in superclass
            .iter()
            .map(|name| (name, true))
            .chain(read.interfaces.iter().map(|name| (name, false)))
        {
            if searched.insert(supertype.clone()) {
                found.extend(matching(supertype, statics));
                self.search(supertype, matching, found, searched);
            }
        }
    }
}
