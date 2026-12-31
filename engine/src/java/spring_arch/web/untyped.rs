//! `web/UntypedTypes.java`: whether a declared type lets a request carry untyped data (`Object`, a JSON tree, or a
//! container or map of them), and which project classes a declared type holds, with the scope their type variables
//! are bound in.
use super::super::Classes;
use super::types::{Bound, Scope, Ty, name};
use std::rc::Rc;

const OBJECT: &str = "java.lang.Object";
const MAP: &str = "java.util.Map";
const JSON_NODES: [&str; 2] = [
    "com.fasterxml.jackson.databind.JsonNode",
    "tools.jackson.databind.JsonNode",
];
const CONTAINERS: [&str; 3] = ["java.lang.Iterable", "java.util.Optional", "java.util.stream.Stream"];
const CLASS_TOKEN: &str = "java.lang.Class";
const FUNCTIONS: &str = "java.util.function.";
const MAP_VALUE: usize = 1;
const DEPTH: usize = 32;

pub struct Untyped<'a> {
    pub classes: &'a Classes,
}

/// `UntypedTypes.describe`: the bound names of a scope, nested, sorted by variable name.
pub fn describe(scope: &Scope, depth: usize) -> String {
    let entries: Vec<String> = scope
        .iter()
        .map(|(variable, bound)| {
            let shown = if depth > DEPTH {
                String::new()
            } else {
                name(&bound.ty) + &describe(&bound.scope, depth + 1)
            };
            format!("{variable}={shown}")
        })
        .collect();
    format!("{{{}}}", entries.join(", "))
}

fn resolve(ty: &Ty, scope: &Rc<Scope>, depth: usize, classes: &Classes) -> Option<Bound> {
    if depth > DEPTH {
        return None;
    }
    match ty {
        Ty::Wildcard(upper, lower) => match (lower.first(), upper.first()) {
            (Some(lower), _) => resolve(lower, scope, depth + 1, classes),
            (None, None) => Some(Bound {
                ty: Ty::Class(classes.erasure(ty)),
                scope: Rc::default(),
            }),
            (None, Some(upper)) => resolve(upper, scope, depth + 1, classes),
        },
        Ty::Variable(variable, _) => {
            let bound = scope.get(variable).filter(|bound| bound.ty != *ty)?;
            resolve(&bound.ty, &bound.scope, depth + 1, classes)
        }
        _ => Some(Bound {
            ty: ty.clone(),
            scope: scope.clone(),
        }),
    }
}

fn is_open(argument: &Ty) -> bool {
    let Ty::Wildcard(upper, lower) = argument else {
        return false;
    };
    lower.is_empty() && upper.first().is_none_or(|bound| name(bound) == OBJECT)
}

impl Untyped<'_> {
    fn project(&self, class: &str) -> bool {
        self.classes.main.contains_key(class)
    }

    pub fn is_untyped(&self, ty: &Ty, scope: &Rc<Scope>) -> bool {
        self.untyped(ty, scope, 0)
    }

    fn untyped(&self, declared: &Ty, outer: &Rc<Scope>, depth: usize) -> bool {
        let Some(Bound { ty, scope }) = resolve(declared, outer, 0, self.classes) else {
            return false;
        };
        if depth > DEPTH {
            return false;
        }
        if let Ty::GenericArray(component) = &ty {
            return self.untyped(component, &scope, depth + 1);
        }
        let raw = self.classes.erasure(&ty);
        if let Some(component) = component_of(&raw) {
            return self.untyped(&Ty::Class(component), &scope, depth + 1);
        }
        if raw == OBJECT || JSON_NODES.iter().any(|node| self.classes.assignable(&raw, node)) {
            return true;
        }
        let map = self.classes.assignable(&raw, MAP);
        if !map
            && !CONTAINERS
                .iter()
                .any(|container| self.classes.assignable(&raw, container))
        {
            return false;
        }
        let Ty::Parameterized(_, arguments) = &ty else {
            return !self.classes.type_parameters(&raw).is_empty()
                || (self.project(&raw) && self.untyped_supertype(&raw, depth));
        };
        if map {
            return arguments.len() > MAP_VALUE && self.untyped(&arguments[MAP_VALUE], &scope, depth + 1);
        }
        arguments
            .iter()
            .any(|argument| self.untyped(argument, &scope, depth + 1))
    }

    fn untyped_supertype(&self, raw: &str, depth: usize) -> bool {
        let (superclass, mut supertypes) = self.classes.supertypes(raw);
        supertypes.extend(superclass);
        supertypes
            .iter()
            .filter(|supertype| !self.classes.assignable(&self.classes.erasure(supertype), raw))
            .any(|supertype| self.untyped(supertype, &Rc::default(), depth + 1))
    }

    /// `projectTypes`: each project class the type holds, with the bindings of its type parameters.
    pub fn project_types(&self, ty: &Ty, scope: &Rc<Scope>, sink: &mut dyn FnMut(&str, Rc<Scope>)) {
        self.collect(ty, scope, sink, 0);
    }

    fn collect(&self, declared: &Ty, outer: &Rc<Scope>, sink: &mut dyn FnMut(&str, Rc<Scope>), depth: usize) {
        let Some(Bound { ty, scope }) = resolve(declared, outer, 0, self.classes) else {
            return;
        };
        if depth > DEPTH {
            return;
        }
        if let Ty::GenericArray(component) = &ty {
            return self.collect(component, &scope, sink, depth + 1);
        }
        let raw = self.classes.erasure(&ty);
        if raw.starts_with('[') {
            return self.collect(&Ty::Class(base_component(&raw)), &scope, sink, depth + 1);
        }
        if raw == CLASS_TOKEN || raw.starts_with(FUNCTIONS) {
            return;
        }
        if self.project(&raw) {
            sink(&raw, self.bindings_of(&ty, &raw, &scope));
        }
        if let Ty::Parameterized(_, arguments) = &ty {
            for argument in arguments {
                self.collect(argument, &scope, sink, depth + 1);
            }
        }
    }

    /// `supertypeScope`: the scope a supertype's own type parameters are bound in.
    pub fn supertype_scope(&self, supertype: &Ty, scope: &Rc<Scope>) -> Rc<Scope> {
        self.bindings_of(supertype, &self.classes.erasure(supertype), scope)
    }

    fn bindings_of(&self, ty: &Ty, raw: &str, scope: &Rc<Scope>) -> Rc<Scope> {
        let mut bound = Scope::new();
        let Ty::Parameterized(_, arguments) = ty else {
            return Rc::new(bound);
        };
        for ((parameter, declared), argument) in self.classes.parameters_of(raw).into_iter().zip(arguments) {
            let open = is_open(argument) && declared.first().is_some_and(|first| name(first) != OBJECT);
            let value = if open {
                Bound {
                    ty: declared[0].clone(),
                    scope: Rc::default(),
                }
            } else {
                Bound {
                    ty: argument.clone(),
                    scope: scope.clone(),
                }
            };
            bound.insert(parameter, value);
        }
        Rc::new(bound)
    }
}

/// An array class's component class: `[Lp.A;` is `p.A`, `[[I` is `[I`, `[I` is `int`.
fn component_of(raw: &str) -> Option<String> {
    let rest = raw.strip_prefix('[')?;
    Some(match rest.strip_prefix('L').and_then(|rest| rest.strip_suffix(';')) {
        Some(class) => class.to_string(),
        None if rest.starts_with('[') => rest.to_string(),
        None => super::types::primitive(rest.chars().next()?).to_string(),
    })
}

fn base_component(raw: &str) -> String {
    let mut current = raw.to_string();
    while let Some(component) = component_of(&current) {
        current = component;
    }
    current
}
