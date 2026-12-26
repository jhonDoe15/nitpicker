//! `HeldTypes.java`: what a class holds in its instance fields.
use super::super::Classes;
use super::super::signature::JType;
use super::super::world::{self, ACC_STATIC, ACC_SYNTHETIC};
use std::collections::{HashMap, HashSet};

const ASSOCIATION_TYPE: &str = "org.jmolecules.ddd.types.Association";
const ASSOCIATION_ANNOTATION: &str = "org.jmolecules.ddd.annotation.Association";
const CLASS_TOKEN: &str = "java.lang.Class";
const FUNCTIONS: &str = "java.util.function.";

/// `HeldTypes.of`: the classes the instance fields of a class and of its superclasses hold (a superclass the model
/// checks on its own ends the walk), type variables bound along the superclass chain. Associations are not held.
pub fn held_types(classes: &Classes, name: &str, checked_on_its_own: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut held = Held {
        classes,
        bindings: HashMap::new(),
        found: Vec::new(),
    };
    let mut visited = HashSet::new();
    let mut current = name.to_string();
    while visited.insert(current.clone()) && (current == name || !checked_on_its_own(&current)) {
        held.add_fields(&current);
        let Some(JType::Class(raw, arguments)) = classes.generic_superclass(&current) else {
            break;
        };
        held.bind(&current, &raw, &arguments);
        current = raw;
    }
    let mut seen = HashSet::new();
    held.found.retain(|found| seen.insert(found.clone()));
    held.found
}

/// The classes held so far, and what the type variables of the current class stand for.
struct Held<'a> {
    classes: &'a Classes,
    bindings: HashMap<String, JType>,
    found: Vec<String>,
}

impl Held<'_> {
    fn add_fields(&mut self, name: &str) {
        let classes = self.classes;
        let fields = classes.class(name).map_or_default(|class| class.fields.as_slice());
        for field in fields {
            if field.access & (ACC_STATIC | ACC_SYNTHETIC) == 0
                && !classes.meta_in(&field.annotations, ASSOCIATION_ANNOTATION)
            {
                self.collect(name, &world::field_type(field), &mut HashSet::new());
            }
        }
    }

    /// Moves on to the superclass that `current` extends with these type arguments.
    fn bind(&mut self, current: &str, superclass: &str, arguments: &[JType]) {
        let parameters = self.classes.type_parameters(superclass);
        self.bindings = parameters
            .iter()
            .zip(arguments)
            .map(|((parameter, _), argument)| {
                let known = match argument {
                    JType::Variable(variable) => self.bindings.get(variable).cloned(),
                    _ => None,
                };
                (parameter.clone(), known.unwrap_or_else(|| tagged(argument, current)))
            })
            .collect();
    }

    /// `HeldTypes.collect`. Variables are looked up by name, as ArchUnit does; one that a subclass passed on unbound
    /// keeps its declaring class after an `@` for its bounds.
    fn collect(&mut self, declaring: &str, kind: &JType, seen: &mut HashSet<String>) {
        match kind {
            JType::Primitive(_) => {}
            JType::Wildcard(upper, lower) => {
                for bound in upper.iter().chain(lower) {
                    self.collect(declaring, bound, seen);
                }
            }
            JType::Variable(written) => self.collect_variable(declaring, written, seen),
            JType::Array(component) => self.collect(declaring, component, seen),
            JType::Class(raw, _) if self.classes.assignable(raw, ASSOCIATION_TYPE) => {}
            JType::Class(raw, arguments) => {
                self.found.push(raw.clone());
                let looked_through = raw != CLASS_TOKEN && !raw.starts_with(FUNCTIONS);
                for argument in arguments.iter().filter(|_| looked_through) {
                    self.collect(declaring, argument, seen);
                }
            }
        }
    }

    fn collect_variable(&mut self, declaring: &str, written: &str, seen: &mut HashSet<String>) {
        let (variable, owner) = written.split_once('@').unwrap_or((written, declaring));
        if !seen.insert(variable.to_string()) {
            return;
        }
        if let Some(bound) = self.bindings.get(variable).cloned() {
            self.collect(declaring, &bound, seen);
            return;
        }
        for upper in self.classes.bounds(owner, &[], variable) {
            self.collect(owner, &upper, seen);
        }
    }
}

/// A type a subclass passes on, its variables marked with the class that declares them.
fn tagged(kind: &JType, declaring: &str) -> JType {
    match kind {
        JType::Variable(variable) if !variable.contains('@') => JType::Variable(format!("{variable}@{declaring}")),
        JType::Class(name, arguments) => JType::Class(
            name.clone(),
            arguments.iter().map(|argument| tagged(argument, declaring)).collect(),
        ),
        JType::Array(component) => JType::Array(Box::new(tagged(component, declaring))),
        JType::Wildcard(upper, lower) => JType::Wildcard(
            upper.iter().map(|bound| tagged(bound, declaring)).collect(),
            lower.iter().map(|bound| tagged(bound, declaring)).collect(),
        ),
        other => other.clone(),
    }
}
