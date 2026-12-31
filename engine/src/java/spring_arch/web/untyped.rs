//! `web/UntypedTypes.java`: whether a declared type lets a request carry untyped data (`Object`, a JSON tree, or a
//! container or map of them), and which project classes a declared type holds, with the scope their type variables
//! are bound in.
use super::super::Classes;
use super::types::{Bound, Scope, Ty, name};
use std::collections::HashMap;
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

/// What a type argument stands for in a scope. A variable stands for what the scope has for it, and a type without
/// variables needs no scope, so that equal types read the same however deep they were reached.
fn bound_argument(argument: &Ty, scope: &Rc<Scope>) -> Bound {
    if let Ty::Variable(variable, _) = argument
        && let Some(bound) = scope.get(variable)
    {
        return bound.clone();
    }
    Bound {
        ty: argument.clone(),
        scope: if names_variable(argument) {
            scope.clone()
        } else {
            Rc::default()
        },
    }
}

fn names_variable(ty: &Ty) -> bool {
    match ty {
        Ty::Variable(..) => true,
        Ty::Class(_) => false,
        Ty::Parameterized(_, arguments) => arguments.iter().any(names_variable),
        Ty::Wildcard(upper, lower) => upper.iter().chain(lower).any(names_variable),
        Ty::GenericArray(component) => names_variable(component),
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
        self.untyped(ty, scope, 0, &mut HashMap::new())
    }

    /// `asked` holds the depth this question last went through each class's supertypes at: only a shallower visit
    /// reaches further, and can add a yes.
    fn untyped(&self, declared: &Ty, outer: &Rc<Scope>, depth: usize, asked: &mut HashMap<String, usize>) -> bool {
        let Some(Bound { ty, scope }) = resolve(declared, outer, 0, self.classes) else {
            return false;
        };
        if depth > DEPTH {
            return false;
        }
        if let Ty::GenericArray(component) = &ty {
            return self.untyped(component, &scope, depth + 1, asked);
        }
        let raw = self.classes.erasure(&ty);
        if let Some(component) = component_of(&raw) {
            return self.untyped(&Ty::Class(component), &scope, depth + 1, asked);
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
                || (self.project(&raw) && self.untyped_supertype(&raw, depth, asked));
        };
        if map {
            return arguments.len() > MAP_VALUE && self.untyped(&arguments[MAP_VALUE], &scope, depth + 1, asked);
        }
        arguments
            .iter()
            .any(|argument| self.untyped(argument, &scope, depth + 1, asked))
    }

    fn untyped_supertype(&self, raw: &str, depth: usize, asked: &mut HashMap<String, usize>) -> bool {
        if asked.get(raw).is_some_and(|at| *at <= depth) {
            return false;
        }
        asked.insert(raw.to_string(), depth);
        let (superclass, mut supertypes) = self.classes.supertypes(raw);
        supertypes.extend(superclass);
        supertypes
            .iter()
            .any(|supertype| self.untyped(supertype, &Rc::default(), depth + 1, asked))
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
                bound_argument(argument, scope)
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
