//! `ddd/Aggregates.java`, `DddModel.java` and `HeldTypes.java`: jMolecules aggregates hold only their own entities.
//! Rules `ddd-aggregate-reference` (a member holds another aggregate's root), `ddd-foreign-entity` (it holds an
//! entity of another aggregate) and `ddd-value-object-reference` (a value object holds an identifiable type).
mod held;

use super::signature::JType;
use super::world::ACC_ANNOTATION;
use super::{Classes, Report};
use held::held_types;
use std::collections::{BTreeSet, HashMap, HashSet};

const AGGREGATE_REFERENCE: &str = "ddd-aggregate-reference";
const FOREIGN_ENTITY: &str = "ddd-foreign-entity";
const VALUE_REFERENCE: &str = "ddd-value-object-reference";
const ROOT_TYPE: &str = "org.jmolecules.ddd.types.AggregateRoot";
const ENTITY_TYPE: &str = "org.jmolecules.ddd.types.Entity";
const VALUE_TYPE: &str = "org.jmolecules.ddd.types.ValueObject";
const ROOT_ANNOTATION: &str = "org.jmolecules.ddd.annotation.AggregateRoot";
const ENTITY_ANNOTATION: &str = "org.jmolecules.ddd.annotation.Entity";
const VALUE_ANNOTATION: &str = "org.jmolecules.ddd.annotation.ValueObject";

struct Model<'a> {
    classes: &'a Classes,
    roots: BTreeSet<String>,
    owners: HashMap<String, BTreeSet<String>>,
    annotated: HashSet<String>,
    values: BTreeSet<String>,
}

impl<'a> Model<'a> {
    fn of(classes: &'a Classes) -> Model<'a> {
        let mut model = Model {
            classes,
            roots: BTreeSet::new(),
            owners: HashMap::new(),
            annotated: HashSet::new(),
            values: BTreeSet::new(),
        };
        for (name, class) in &classes.main {
            if class.access & ACC_ANNOTATION == 0 {
                model.add_class(name);
            }
        }
        for root in model.roots.clone() {
            model.collect_held(&root, &root, &mut HashSet::new());
        }
        model.owners.retain(|_, owners| !owners.is_empty());
        model
    }

    fn add_class(&mut self, name: &str) {
        let classes = self.classes;
        if self.is_root(name) {
            self.roots.insert(name.to_string());
        } else if classes.assignable(name, ENTITY_TYPE) && name != ENTITY_TYPE {
            if let Some(owner) = TypeArgument::of(classes, ENTITY_TYPE).find(name, &HashMap::new()) {
                self.owners.insert(name.to_string(), BTreeSet::from([owner]));
            }
        } else if classes.meta_annotated(name, ENTITY_ANNOTATION) {
            self.annotated.insert(name.to_string());
            self.owners.insert(name.to_string(), BTreeSet::new());
        }
        if classes.assignable(name, VALUE_TYPE) || classes.meta_annotated(name, VALUE_ANNOTATION) {
            self.values.insert(name.to_string());
        }
    }

    /// The roots and the entities, each with the aggregates it belongs to.
    fn members(&self) -> Vec<(&String, BTreeSet<String>)> {
        let roots = self.roots.iter().map(|root| (root, BTreeSet::from([root.clone()])));
        roots
            .chain(self.owners.iter().map(|(entity, owners)| (entity, owners.clone())))
            .collect()
    }

    fn check_member(&self, member: &str, aggregates: &BTreeSet<String>, report: &mut Report) {
        for held in self.held_types(member).iter().filter(|held| *held != member) {
            if self.is_root(held) {
                if !self.same_aggregate(aggregates, held) {
                    report.add(AGGREGATE_REFERENCE, member, held);
                }
                continue;
            }
            let owners = self.owners.get(held).into_iter().flatten();
            for owner in owners.filter(|owner| !self.same_aggregate(aggregates, owner)) {
                report.add(FOREIGN_ENTITY, member, &format!("{owner}:{held}"));
            }
        }
    }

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

pub fn check(report: &mut Report) {
    let model = Model::of(report.classes);
    for (member, aggregates) in model.members() {
        model.check_member(member, &aggregates, report);
    }
    for value in &model.values {
        let held = model.held_types(value);
        for target in held.iter().filter(|target| model.is_identifiable(target)) {
            report.add(VALUE_REFERENCE, value, target);
        }
    }
}

/// The search for what a type gives as the first type argument of a supertype.
struct TypeArgument<'a> {
    classes: &'a Classes,
    target: &'a str,
    visited: HashSet<String>,
}

impl<'a> TypeArgument<'a> {
    fn of(classes: &'a Classes, target: &'a str) -> TypeArgument<'a> {
        TypeArgument {
            classes,
            target,
            visited: HashSet::new(),
        }
    }

    /// `DddModel.argumentOf`: the class a type gives as the first type argument of `target` along its supertypes
    /// (interfaces first), following type variables bound on the way. None for a wildcard or an unbound variable.
    fn find(&mut self, name: &str, bindings: &HashMap<String, JType>) -> Option<String> {
        if !self.visited.insert(name.to_string()) {
            return None;
        }
        let classes = self.classes;
        for supertype in classes
            .generic_interfaces(name)
            .into_iter()
            .chain(classes.generic_superclass(name))
        {
            let JType::Class(raw, written) = &supertype else {
                continue;
            };
            let arguments: Vec<Option<JType>> = written.iter().map(|argument| bound(argument, bindings)).collect();
            if raw == self.target {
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
            if let Some(found) = self.find(raw, &next) {
                return Some(found);
            }
        }
        None
    }
}

/// What a type argument stands for under the bindings; nothing for a wildcard or an unbound variable.
fn bound(argument: &JType, bindings: &HashMap<String, JType>) -> Option<JType> {
    match argument {
        JType::Variable(variable) => bindings.get(variable).cloned(),
        JType::Wildcard(..) => None,
        other => Some(other.clone()),
    }
}
