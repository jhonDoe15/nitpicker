//! `NestedConstraintsNotCascaded` (#5012): validation goes into a field's own type only where `@Valid` is written, so
//! in a type that is validated, the constraints of a nested object or list element without it are never checked.
use super::shape::{CASCADE, Class, Member, class_of, held, marked};
use super::{PROPERTIES, VALIDATED, names, simple};
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, parent, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::{annotation_names, modifiers};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver, class_at};
use crate::java::validation::provider::carries;
use crate::java::wiring::in_main;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tree_sitter::Node;

pub const ID: &str = "NestedConstraintsNotCascaded";

/// A parameter Spring fills from the request, or a class whose `@Valid` parameters are checked.
const BOUND: [&str; 3] = ["RequestBody", "RequestPart", "ModelAttribute"];
const CHECKING: [&str; 4] = ["Controller", "RestController", "Validated", "Path"];

#[derive(Default)]
struct Seen {
    classes: HashMap<String, Class>,
    entries: Vec<String>,
    /// Type and method names mentioned in a file that calls `validate` or implements a validator.
    by_hand: HashSet<String>,
}

impl Seen {
    /// The classes validation reaches from an entry, in order.
    fn validated(&self) -> Vec<&String> {
        let mut open: Vec<&String> = self.entries.iter().collect();
        let mut reached = HashSet::new();
        while let Some(name) = open.pop() {
            let Some(class) = self.classes.get(name).filter(|class| !class.ambiguous) else {
                continue;
            };
            if reached.insert(name) {
                let cascaded = class.members.iter().filter(|member| member.cascaded);
                open.extend(class.supers.iter().chain(cascaded.flat_map(|member| &member.holds)));
            }
        }
        let mut ordered: Vec<&String> = reached.into_iter().collect();
        ordered.sort();
        ordered
    }

    /// Whether the class has constraints that nothing else is seen to check. A type validated on its own endpoint is
    /// often reused as a reference by id, so it is left out.
    fn unchecked(&self, name: &String, own_input: &HashSet<&String>) -> bool {
        self.classes
            .get(name)
            .is_some_and(|class| class.constrained && !class.entity && !class.identified)
            && !own_input.contains(name)
            && !self.by_hand.contains(simple(name))
    }
}

#[derive(Default)]
pub struct NestedConstraintsNotCascaded(Mutex<Seen>);

/// `@Validated(Group.class)` checks only that group, so what `@Valid` would add is not known.
fn validated_without_group(file: &SourceFile, scope: &FileScope, parameter: Node) -> bool {
    marked(file, scope, parameter, &[VALIDATED])
        && modifiers(parameter).is_some_and(|holder| !file.text_of(holder).contains(".class"))
}

/// Whether something checks the parameter: `@Validated` on it, or `@Valid` where Spring or a container looks.
fn entry(file: &SourceFile, scope: &FileScope, parameter: Node) -> bool {
    let method = parent(parameter)
        .and_then(parent)
        .filter(|owner| owner.kind() == "method_declaration");
    let Some(owner) = method.and_then(parent).and_then(parent) else {
        return false;
    };
    validated_without_group(file, scope, parameter)
        || marked(file, scope, parameter, &CASCADE)
            && (carries(file, parameter, &BOUND) || carries(file, owner, &CHECKING))
}

/// The types `name` extends or implements, however far up, those outside the run included.
fn above<'c>(classes: &'c HashMap<String, Class>, name: &str) -> HashSet<&'c String> {
    let mut found = HashSet::new();
    let mut open: Vec<&String> = classes.get(name).map_or_default(|class| class.supers.iter().collect());
    while let Some(next) = open.pop() {
        if found.insert(next) {
            open.extend(classes.get(next).into_iter().flat_map(|class| &class.supers));
        }
    }
    found
}

/// The fields, by declaring class, that a getter with `@Valid` above or below the class cascades into.
fn cascaded_elsewhere(classes: &HashMap<String, Class>) -> HashSet<(&String, &String)> {
    let mut found = HashSet::new();
    for (name, class) in classes {
        for higher in above(classes, name) {
            found.extend(class.cascading_getters.iter().map(|field| (higher, field)));
            let inherited = classes
                .get(higher)
                .into_iter()
                .flat_map(|higher| &higher.cascading_getters);
            found.extend(inherited.map(|field| (name, field)));
        }
    }
    found
}

impl FileRule for NestedConstraintsNotCascaded {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, _out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if !in_main(project, &file.path) {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        let by_hand = [
            ".validate(",
            ".validateProperty(",
            ".validateValue(",
            "ConstraintValidator<",
        ]
        .iter()
        .any(|call| file.text.contains(call));
        let mut classes = Vec::new();
        let mut entries = Vec::new();
        let mut mentioned = Vec::new();
        walk(file.tree.root_node(), |node| match node.kind() {
            "class_declaration" | "record_declaration" | "interface_declaration" => {
                let Some(name) = class_at(&scope, node, node) else {
                    return;
                };
                let annotated = annotation_names(file, node);
                if annotated.iter().any(|written| names(&scope, written, PROPERTIES))
                    && annotated.iter().any(|written| names(&scope, written, VALIDATED))
                {
                    entries.push(name.clone());
                }
                classes.push((name, class_of(file, &scope, &resolver, node)));
            }
            "formal_parameter" if entry(file, &scope, node) => {
                let kind = node.child_by_field_name("type");
                entries.extend(kind.map_or_default(|kind| held(file, &resolver, kind)));
            }
            "type_identifier" if by_hand => mentioned.push(file.text_of(node).to_string()),
            "method_invocation" if by_hand => {
                mentioned.extend(
                    node.child_by_field_name("name")
                        .map(|name| file.text_of(name).to_string()),
                );
            }
            _ => {}
        });
        if let Ok(mut seen) = self.0.lock() {
            for (name, class) in classes {
                seen.classes
                    .entry(name)
                    .and_modify(|known| known.ambiguous = true)
                    .or_insert(class);
            }
            seen.entries.extend(entries);
            seen.by_hand.extend(mentioned);
        }
    }
    fn finish(&self, _project: &Project, out: &mut Vec<Finding>) {
        let Ok(mut held_back) = self.0.lock() else { return };
        let seen = std::mem::take(&mut *held_back);
        let cascaded = cascaded_elsewhere(&seen.classes);
        let own_input: HashSet<&String> = seen.entries.iter().collect();
        let reached = seen.validated();
        for name in reached.iter().filter(|name| !seen.by_hand.contains(simple(name))) {
            let members = &seen.classes[*name].members;
            for member in members {
                let getter = format!("get{}", member.name);
                if cascaded.contains(&(*name, &member.name))
                    || seen.by_hand.iter().any(|called| called.eq_ignore_ascii_case(&getter))
                {
                    continue;
                }
                let nested = member.holds.iter().find(|held| seen.unchecked(held, &own_input));
                let (Some(finding), Some(nested)) = (&member.open, nested) else {
                    continue;
                };
                if member.many || !picked(members, nested) {
                    let mut finding = finding.clone();
                    finding.message = message(name, member, nested);
                    out.push(finding);
                }
            }
        }
    }
}

/// One value beside a checked list of the same class picks one of its elements.
fn picked(members: &[Member], class: &String) -> bool {
    members
        .iter()
        .any(|list| list.many && list.cascaded && list.holds.contains(class))
}

fn message(name: &str, member: &Member, nested: &str) -> String {
    format!(
        "The constraints of `{}` are never checked through `{}`: `{}` is validated, and validation only goes into a \
         field that has `@Valid`.",
        simple(nested),
        member.name,
        simple(name)
    )
}
