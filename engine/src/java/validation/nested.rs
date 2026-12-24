//! `NestedConstraintsNotCascaded` (#5012): validation goes into a field's own type only where `@Valid` is written, so
//! in a type that is validated, the constraints of a nested object or list element without it are never checked.
use super::{constraint, names};
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, children, named_children, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::{annotation_names, has_modifier, report};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver, class_at};
use crate::java::wiring::in_main;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tree_sitter::Node;

pub const ID: &str = "NestedConstraintsNotCascaded";

const CASCADE: [&str; 2] = ["jakarta.validation.Valid", "javax.validation.Valid"];
const VALIDATED: &str = "org.springframework.validation.annotation.Validated";
const PROPERTIES: &str = "org.springframework.boot.context.properties.ConfigurationProperties";
/// A field with one of these is not filled from the validated input, or is a relation that is meant to stay out.
const LEFT_OUT: [&str; 11] = [
    "JsonIgnore",
    "JsonProperty",
    "JsonIncludeProperties",
    "JsonIgnoreProperties",
    "JsonIdentityReference",
    "Transient",
    "ManyToOne",
    "OneToMany",
    "OneToOne",
    "ManyToMany",
    "Null",
];
const CONTAINERS: [&str; 6] = ["List", "Set", "Collection", "Optional", "Map", "Iterable"];

struct Member {
    /// The project classes the field holds, itself or as elements.
    holds: Vec<String>,
    cascaded: bool,
    /// The finding to report when a held class has constraints.
    open: Option<Finding>,
    name: String,
}

#[derive(Default)]
struct Class {
    members: Vec<Member>,
    constrained: bool,
    entity: bool,
    /// Has an `id` and constraints on other members: elsewhere it may stand for a stored object named by its id.
    identified: bool,
}

#[derive(Default)]
struct Seen {
    classes: HashMap<String, Class>,
    entries: Vec<String>,
    /// Simple names mentioned in a file that calls `validate` or implements a validator.
    by_hand: HashSet<String>,
}

#[derive(Default)]
pub struct NestedConstraintsNotCascaded(Mutex<Seen>);

fn simple(written: &str) -> &str {
    let bare = written.split('<').next().unwrap_or(written).trim();
    bare.rsplit('.').next().unwrap_or(bare)
}

fn marked(file: &SourceFile, scope: &FileScope, node: Node, wanted: &[&str]) -> bool {
    annotation_names(file, node)
        .iter()
        .any(|written| wanted.iter().any(|full| names(scope, written, full)))
}

/// Whether `@Valid` is written on the declaration or anywhere in its type, as in `List<@Valid Line>`.
fn cascades(file: &SourceFile, scope: &FileScope, member: Node) -> bool {
    if marked(file, scope, member, &CASCADE) {
        return true;
    }
    let mut found = false;
    if let Some(kind) = member.child_by_field_name("type") {
        walk(kind, |node| {
            let written = node.child_by_field_name("name").map(|name| file.text_of(name));
            found |= matches!(node.kind(), "marker_annotation" | "annotation")
                && written.is_some_and(|written| CASCADE.iter().any(|full| names(scope, written, full)));
        });
    }
    found
}

/// The classes a declared type holds: itself, or the arguments of a standard container.
fn held(file: &SourceFile, resolver: &Resolver, kind: Node) -> Vec<String> {
    let mut found = Vec::new();
    let mut open = vec![kind];
    while let Some(at) = open.pop() {
        match at.kind() {
            "type_identifier" | "scoped_type_identifier" => found.extend(resolver.class_name(at, file.text_of(at))),
            "generic_type" => {
                let parts = named_children(at);
                let raw = parts.first().map_or("", |raw| simple(file.text_of(*raw)));
                if CONTAINERS.contains(&raw) {
                    open.extend(parts.iter().skip(1).flat_map(|arguments| named_children(*arguments)));
                }
            }
            "array_type" => open.extend(at.child_by_field_name("element")),
            "annotated_type" => open.extend(named_children(at)),
            _ => {}
        }
    }
    found
}

/// The getter of a field may carry the annotations instead of the field.
fn getter_of<'t>(file: &SourceFile, members: &[Node<'t>], field: &str) -> Option<Node<'t>> {
    let mut letters = field.chars();
    let capital = letters.next()?.to_ascii_uppercase();
    let wanted = format!("get{capital}{}", letters.as_str());
    members.iter().copied().find(|member| {
        member.kind() == "method_declaration"
            && member
                .child_by_field_name("name")
                .is_some_and(|name| file.text_of(name) == wanted)
    })
}

fn name_node(member: Node<'_>) -> Option<Node<'_>> {
    member
        .child_by_field_name("declarator")
        .unwrap_or(member)
        .child_by_field_name("name")
}

fn member_name<'f>(file: &'f SourceFile, member: Node) -> Option<&'f str> {
    name_node(member).map(|name| file.text_of(name))
}

fn class_of(file: &SourceFile, scope: &FileScope, resolver: &Resolver, node: Node) -> Class {
    let components = node
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    let body = node.child_by_field_name("body").map(named_children).unwrap_or_default();
    let mut class = Class {
        entity: annotation_names(file, node)
            .iter()
            .any(|written| matches!(simple(written), "Entity" | "Document")),
        ..Class::default()
    };
    let (mut has_id, mut constrained_beside_id) = (false, false);
    for member in components.iter().chain(&body) {
        let constrains = annotation_names(file, *member)
            .into_iter()
            .any(|written| constraint(scope, written).is_some());
        class.constrained |= constrains;
        constrained_beside_id |= constrains && member_name(file, *member) != Some("id");
        has_id |= member_name(file, *member) == Some("id");
        if !matches!(member.kind(), "formal_parameter" | "field_declaration") || has_modifier(*member, "static") {
            continue;
        }
        let Some(kind) = member.child_by_field_name("type") else {
            continue;
        };
        let holder = member.child_by_field_name("declarator").unwrap_or(*member);
        let Some(named) = holder.child_by_field_name("name") else {
            continue;
        };
        let name = file.text_of(named).to_string();
        let getter = getter_of(file, &body, &name);
        let around = std::iter::once(*member).chain(getter);
        let cascaded = around.clone().any(|at| cascades(file, scope, at));
        let left_out = around
            .flat_map(|at| annotation_names(file, at))
            .any(|written| LEFT_OUT.contains(&simple(written)));
        let holds = held(file, resolver, kind);
        let open = (!cascaded && !left_out && !holds.is_empty()).then(|| {
            let mut one = Vec::new();
            report(&mut one, file, named, ID, String::new());
            one.pop()
        });
        class.members.push(Member {
            holds,
            cascaded,
            open: open.flatten(),
            name,
        });
    }
    class.identified = has_id && constrained_beside_id;
    class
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
        let by_hand = file.text.contains(".validate") || file.text.contains("ConstraintValidator<");
        let mut classes = Vec::new();
        let mut entries = Vec::new();
        let mut mentioned = Vec::new();
        walk(file.tree.root_node(), |node| match node.kind() {
            "class_declaration" | "record_declaration" => {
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
            "formal_parameter" if children(node).len() > 1 => {
                let validated = marked(file, &scope, node, &CASCADE) || marked(file, &scope, node, &[VALIDATED]);
                let of_method = crate::engine::source::parent(node)
                    .and_then(crate::engine::source::parent)
                    .is_some_and(|owner| owner.kind() == "method_declaration");
                if validated && of_method {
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
            seen.classes.extend(classes);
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
            let Some(class) = seen.classes.get(&name) else { continue };
            if !reached.insert(name.clone()) {
                continue;
            }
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
        for name in &reached {
            if seen.by_hand.contains(simple(name)) {
                continue;
            }
            for member in seen.classes[name].members.iter() {
                let (Some(finding), Some(nested)) = (&member.open, member.holds.iter().find_map(checked)) else {
                    continue;
                };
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
