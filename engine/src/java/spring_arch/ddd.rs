//! `ddd/Aggregates.java`, `DddModel.java` and `HeldTypes.java`: jMolecules aggregates hold only their own entities.
//! Rules `ddd-aggregate-reference` (a member holds another aggregate's root), `ddd-foreign-entity` (it holds an
//! entity of another aggregate) and `ddd-value-object-reference` (a value object holds an identifiable type).
use super::signature::JType;
use super::world::{self, ACC_ANNOTATION, ACC_STATIC, ACC_SYNTHETIC};
use super::{Classes, Found, add};
use std::collections::{BTreeSet, HashMap, HashSet};

const AGGREGATE_REFERENCE: &str = "ddd-aggregate-reference";
const FOREIGN_ENTITY: &str = "ddd-foreign-entity";
const VALUE_REFERENCE: &str = "ddd-value-object-reference";
const ROOT_TYPE: &str = "org.jmolecules.ddd.types.AggregateRoot";
const ENTITY_TYPE: &str = "org.jmolecules.ddd.types.Entity";
const VALUE_TYPE: &str = "org.jmolecules.ddd.types.ValueObject";
const ASSOCIATION_TYPE: &str = "org.jmolecules.ddd.types.Association";
const ROOT_ANNOTATION: &str = "org.jmolecules.ddd.annotation.AggregateRoot";
const ENTITY_ANNOTATION: &str = "org.jmolecules.ddd.annotation.Entity";
const VALUE_ANNOTATION: &str = "org.jmolecules.ddd.annotation.ValueObject";
const ASSOCIATION_ANNOTATION: &str = "org.jmolecules.ddd.annotation.Association";
const CLASS_TOKEN: &str = "java.lang.Class";
const FUNCTIONS: &str = "java.util.function.";

struct Model<'a> {
    classes: &'a Classes,
    roots: BTreeSet<String>,
    owners: HashMap<String, BTreeSet<String>>,
    annotated: HashSet<String>,
    values: BTreeSet<String>,
}

impl Model<'_> {
    fn is_root(&self, name: &str) -> bool {
        (self.classes.assignable(name, ROOT_TYPE) && name != ROOT_TYPE)
            || self.classes.meta_annotated(name, ROOT_ANNOTATION)
    }

    fn is_identifiable(&self, name: &str) -> bool {
        self.is_root(name)
            || (self.classes.assignable(name, ENTITY_TYPE) && name != ENTITY_TYPE)
            || self.classes.meta_annotated(name, ENTITY_ANNOTATION)
    }

    fn same_aggregate(&self, aggregates: &BTreeSet<String>, root: &str) -> bool {
        aggregates
            .iter()
            .any(|aggregate| self.classes.assignable(root, aggregate) || self.classes.assignable(aggregate, root))
    }

    fn held_types(&self, name: &str) -> Vec<String> {
        let own =
            |found: &str| self.roots.contains(found) || self.owners.contains_key(found) || self.values.contains(found);
        held_types(self.classes, name, &own)
    }

    fn collect_held(&mut self, holder: &str, root: &str, visited: &mut HashSet<String>) {
        if !visited.insert(holder.to_string()) {
            return;
        }
        for held in self.held_types(holder) {
            let Some(owners) = self.owners.get(&held) else { continue };
            if self.annotated.contains(&held) {
                self.owners.get_mut(&held).expect("owners").insert(root.to_string());
                self.collect_held(&held, root, visited);
            } else if self.same_aggregate(owners, root) {
                self.collect_held(&held, root, visited);
            }
        }
    }
}

pub fn check(classes: &Classes, sink: &mut Vec<Found>) {
    let mut model = Model {
        classes,
        roots: BTreeSet::new(),
        owners: HashMap::new(),
        annotated: HashSet::new(),
        values: BTreeSet::new(),
    };
    for (name, class) in &classes.main {
        if class.access & ACC_ANNOTATION != 0 {
            continue;
        }
        if model.is_root(name) {
            model.roots.insert(name.clone());
        } else if classes.assignable(name, ENTITY_TYPE) && name != ENTITY_TYPE {
            if let Some(owner) = argument_of(classes, name, ENTITY_TYPE, &HashMap::new(), &mut HashSet::new()) {
                model.owners.insert(name.clone(), BTreeSet::from([owner]));
            }
        } else if classes.meta_annotated(name, ENTITY_ANNOTATION) {
            model.annotated.insert(name.clone());
            model.owners.insert(name.clone(), BTreeSet::new());
        }
        if classes.assignable(name, VALUE_TYPE) || classes.meta_annotated(name, VALUE_ANNOTATION) {
            model.values.insert(name.clone());
        }
    }
    for root in model.roots.clone() {
        model.collect_held(&root, &root, &mut HashSet::new());
    }
    model.owners.retain(|_, owners| !owners.is_empty());
    let mut members: Vec<(String, BTreeSet<String>)> = model
        .roots
        .iter()
        .map(|root| (root.clone(), BTreeSet::from([root.clone()])))
        .collect();
    members.extend(
        model
            .owners
            .iter()
            .map(|(entity, owners)| (entity.clone(), owners.clone())),
    );
    for (member, aggregates) in &members {
        for held in model.held_types(member).iter().filter(|held| *held != member) {
            if model.is_root(held) {
                if !model.same_aggregate(aggregates, held) {
                    add(sink, classes, AGGREGATE_REFERENCE, member, held);
                }
                continue;
            }
            for owner in model
                .owners
                .get(held)
                .into_iter()
                .flatten()
                .filter(|owner| !model.same_aggregate(aggregates, owner))
            {
                add(sink, classes, FOREIGN_ENTITY, member, &format!("{owner}:{held}"));
            }
        }
    }
    for value in &model.values {
        for target in model
            .held_types(value)
            .into_iter()
            .filter(|target| model.is_identifiable(target))
        {
            add(sink, classes, VALUE_REFERENCE, value, &target);
        }
    }
}

/// `DddModel.argumentOf`: the class a type gives as the first type argument of `target` along its supertypes
/// (interfaces first), following type variables bound on the way. None for a wildcard or an unbound variable.
fn argument_of(
    classes: &Classes,
    name: &str,
    target: &str,
    bindings: &HashMap<String, JType>,
    visited: &mut HashSet<String>,
) -> Option<String> {
    if !visited.insert(name.to_string()) {
        return None;
    }
    let supertypes = classes
        .generic_interfaces(name)
        .into_iter()
        .chain(classes.generic_superclass(name));
    for supertype in supertypes {
        let JType::Class(raw, written) = &supertype else {
            continue;
        };
        let arguments: Vec<Option<JType>> = written
            .iter()
            .map(|argument| match argument {
                JType::Variable(variable) => bindings.get(variable).cloned(),
                JType::Wildcard(..) => None,
                other => Some(other.clone()),
            })
            .collect();
        if raw == target {
            return match arguments.first() {
                Some(Some(JType::Class(owner, _))) => Some(owner.clone()),
                _ => None,
            };
        }
        let parameters = classes.type_parameters(raw);
        let next: HashMap<String, JType> = parameters
            .iter()
            .zip(&arguments)
            .filter_map(|((parameter, _), argument)| Some((parameter.clone(), argument.clone()?)))
            .collect();
        if let Some(found) = argument_of(classes, raw, target, &next, visited) {
            return Some(found);
        }
    }
    None
}

/// `HeldTypes.of`: the classes the instance fields of a class and of its superclasses hold (a superclass the model
/// checks on its own ends the walk), type variables bound along the superclass chain. Associations are not held.
fn held_types(classes: &Classes, name: &str, checked_on_its_own: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut held = Vec::new();
    let mut bindings: HashMap<String, JType> = HashMap::new();
    let mut visited = HashSet::new();
    let mut current = name.to_string();
    while visited.insert(current.clone()) && (current == name || !checked_on_its_own(&current)) {
        if let Some(class) = classes.class(&current) {
            for field in &class.fields {
                if field.access & (ACC_STATIC | ACC_SYNTHETIC) == 0
                    && !classes.meta_in(&field.annotations, ASSOCIATION_ANNOTATION)
                {
                    collect(
                        classes,
                        &current,
                        &world::field_type(field),
                        &bindings,
                        &mut held,
                        &mut HashSet::new(),
                    );
                }
            }
        }
        let Some(JType::Class(raw, arguments)) = classes.generic_superclass(&current) else {
            break;
        };
        let parameters = classes.type_parameters(&raw);
        bindings = parameters
            .iter()
            .zip(arguments)
            .map(|((parameter, _), argument)| {
                let bound = match &argument {
                    JType::Variable(variable) => bindings
                        .get(variable)
                        .cloned()
                        .unwrap_or_else(|| tagged(&argument, &current)),
                    _ => tagged(&argument, &current),
                };
                (parameter.clone(), bound)
            })
            .collect();
        current = raw;
    }
    let mut seen = HashSet::new();
    held.retain(|found| seen.insert(found.clone()));
    held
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

/// `HeldTypes.collect`. Variables are looked up by name, as ArchUnit does; one that a subclass passed on unbound
/// keeps its declaring class after an `@` for its bounds.
fn collect(
    classes: &Classes,
    declaring: &str,
    kind: &JType,
    bindings: &HashMap<String, JType>,
    sink: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    match kind {
        JType::Primitive(_) => {}
        JType::Wildcard(upper, lower) => {
            for bound in upper.iter().chain(lower) {
                collect(classes, declaring, bound, bindings, sink, seen);
            }
        }
        JType::Variable(written) => {
            let (variable, owner) = written.split_once('@').unwrap_or((written, declaring));
            if !seen.insert(variable.to_string()) {
                return;
            }
            match bindings.get(variable) {
                Some(bound) => collect(classes, declaring, bound, bindings, sink, seen),
                None => {
                    for upper in classes.bounds(owner, &[], variable) {
                        collect(classes, owner, &upper, bindings, sink, seen);
                    }
                }
            }
        }
        JType::Array(component) => collect(classes, declaring, component, bindings, sink, seen),
        JType::Class(raw, arguments) => {
            if classes.assignable(raw, ASSOCIATION_TYPE) {
                return;
            }
            sink.push(raw.clone());
            if raw != CLASS_TOKEN && !raw.starts_with(FUNCTIONS) {
                for argument in arguments {
                    collect(classes, declaring, argument, bindings, sink, seen);
                }
            }
        }
    }
}
