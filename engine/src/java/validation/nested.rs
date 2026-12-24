//! `NestedConstraintsNotCascaded` (#5012): validation goes into a field's own type only where `@Valid` is written, so
//! in a type that is validated, the constraints of a nested object or list element without it are never checked.
use super::shape::{CASCADE, Class, class_of, held, marked};
use super::{names, simple};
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

const VALIDATED: &str = "org.springframework.validation.annotation.Validated";
const PROPERTIES: &str = "org.springframework.boot.context.properties.ConfigurationProperties";
#[derive(Default)]
struct Seen {
    classes: HashMap<String, Class>,
    entries: Vec<String>,
    /// Simple names mentioned in a file that calls `validate` or implements a validator.
    by_hand: HashSet<String>,
}

#[derive(Default)]
pub struct NestedConstraintsNotCascaded(Mutex<Seen>);

/// `@Validated(Group.class)` checks only that group, so what `@Valid` would add is not known.
fn validated_without_group(file: &SourceFile, scope: &FileScope, parameter: Node) -> bool {
    marked(file, scope, parameter, &[VALIDATED])
        && modifiers(parameter).is_some_and(|holder| !file.text_of(holder).contains(".class"))
}

/// Whether a supertype's getter for the field carries `@Valid`.
fn inherits_cascade(classes: &HashMap<String, Class>, name: &str, field: &str) -> bool {
    let mut open: Vec<&String> = classes
        .get(name)
        .map(|class| class.supers.iter().collect())
        .unwrap_or_default();
    let mut seen = 0;
    while let Some(above) = open.pop().and_then(|name| classes.get(name)) {
        if above.cascading_getters.iter().any(|getter| getter == field) {
            return true;
        }
        seen += 1;
        if seen < 32 {
            open.extend(&above.supers);
        }
    }
    false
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
        let by_hand = file.text.contains(".validate(") || file.text.contains("ConstraintValidator<");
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
            "formal_parameter" => {
                let of_method = parent(node)
                    .and_then(parent)
                    .is_some_and(|owner| owner.kind() == "method_declaration");
                if of_method && (marked(file, &scope, node, &CASCADE) || validated_without_group(file, &scope, node)) {
                    entries.extend(
                        node.child_by_field_name("type")
                            .map(|kind| held(file, &resolver, kind))
                            .unwrap_or_default(),
                    );
                }
            }
            "type_identifier" if by_hand => mentioned.push(file.text_of(node).to_string()),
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
        // A type that is validated on its own endpoint is often reused elsewhere as a reference by id, where its other
        // constraints are not meant to apply, so only types written to be nested are reported.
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
            // Inherited fields are validated with the object, so a supertype is reached with it.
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
        let mut ordered: Vec<&String> = reached.iter().collect();
        ordered.sort();
        for name in ordered {
            if seen.by_hand.contains(simple(name)) {
                continue;
            }
            let members = &seen.classes[name].members;
            for member in seen.classes[name]
                .members
                .iter()
                .filter(|member| !inherits_cascade(&seen.classes, name, &member.name))
            {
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
