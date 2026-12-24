//! `NestedConstraintsNotCascaded` (#5012): validation goes into a field's own type only where `@Valid` is written, so
//! in a type that is validated, the constraints of a nested object or list element without it are never checked.
use super::shape::{CASCADE, Class, class_of, held, marked};
use super::{PROPERTIES, VALIDATED, names, simple};
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, parent, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::{annotation_names, modifiers};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver, class_at};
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

#[derive(Default)]
pub struct NestedConstraintsNotCascaded(Mutex<Seen>);

/// `@Validated(Group.class)` checks only that group, so what `@Valid` would add is not known.
fn validated_without_group(file: &SourceFile, scope: &FileScope, parameter: Node) -> bool {
    marked(file, scope, parameter, &[VALIDATED])
        && modifiers(parameter).is_some_and(|holder| !file.text_of(holder).contains(".class"))
}

/// Whether an annotation's simple name is one of `wanted`.
fn carries(file: &SourceFile, node: Node, wanted: &[&str]) -> bool {
    annotation_names(file, node)
        .iter()
        .any(|written| wanted.contains(&simple(written)))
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
    let mut open: Vec<&String> = classes
        .get(name)
        .map(|class| class.supers.iter().collect())
        .unwrap_or_default();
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
                entries.extend(kind.map(|kind| held(file, &resolver, kind)).unwrap_or_default());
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
        let mut seen = std::mem::take(&mut *held_back);
        // A type validated on its own endpoint is often reused as a reference by id, so it is not reported.
        let own_input: HashSet<String> = seen.entries.iter().cloned().collect();
        let mut open = std::mem::take(&mut seen.entries);
        let mut reached = HashSet::new();
        while let Some(name) = open.pop() {
            let Some(class) = seen.classes.get(&name).filter(|class| !class.ambiguous) else {
                continue;
            };
            if !reached.insert(name.clone()) {
                continue;
            }
            open.extend(class.supers.iter().cloned());
            open.extend(
                class
                    .members
                    .iter()
                    .filter(|member| member.cascaded)
                    .flat_map(|member| member.holds.clone()),
            );
        }
        let checked = |name: &String| {
            let found = seen.classes.get(name)?;
            (found.constrained
                && !found.entity
                && !found.identified
                && !own_input.contains(name)
                && !seen.by_hand.contains(simple(name)))
            .then(|| name.clone())
        };
        let cascaded = cascaded_elsewhere(&seen.classes);
        let mut ordered: Vec<&String> = reached.iter().collect();
        ordered.sort();
        for name in ordered {
            if seen.by_hand.contains(simple(name)) {
                continue;
            }
            let members = &seen.classes[name].members;
            for member in members.iter().filter(|member| {
                let getter = format!("get{}", member.name);
                !cascaded.contains(&(name, &member.name))
                    && !seen.by_hand.iter().any(|called| called.eq_ignore_ascii_case(&getter))
            }) {
                let (Some(finding), Some(nested)) = (&member.open, member.holds.iter().find_map(checked)) else {
                    continue;
                };
                // One value beside a checked list of the same class picks one of its elements.
                let picked = !member.many
                    && members
                        .iter()
                        .any(|list| list.many && list.cascaded && list.holds.contains(&nested));
                if picked {
                    continue;
                }
                let mut finding = finding.clone();
                finding.message = format!(
                    "The constraints of `{}` are never checked through `{}`: `{}` is validated, and validation only \
                     goes into a field that has `@Valid`.",
                    simple(&nested),
                    member.name,
                    simple(name)
                );
                out.push(finding);
            }
        }
    }
}
