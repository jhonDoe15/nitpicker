//! What one class of a validated input looks like: the classes its fields hold, and where `@Valid` is written.
use super::{constraint, is_getter, names, simple};
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, children, named_children, walk};
use crate::java::helpers::{annotation_names, has_modifier, modifiers, report};
use crate::java::types::scope::{FileScope, Resolver};
use tree_sitter::Node;

pub const CASCADE: [&str; 2] = ["jakarta.validation.Valid", "javax.validation.Valid"];
/// A field with one of these is not filled from the validated input, or is a relation that is meant to stay out.
const LEFT_OUT: [&str; 10] = [
    "JsonIgnore",
    "JsonIncludeProperties",
    "JsonIdentityReference",
    "Transient",
    "ManyToOne",
    "OneToMany",
    "OneToOne",
    "ManyToMany",
    "Null",
    "JsonBackReference",
];
const CONTAINERS: [&str; 6] = ["List", "Set", "Collection", "Optional", "Map", "Iterable"];

pub struct Member {
    /// The project classes the field holds, itself or as elements.
    pub holds: Vec<String>,
    pub cascaded: bool,
    /// Holds its classes as elements, not as one value.
    pub many: bool,
    /// The finding to report when a held class has constraints.
    pub open: Option<Finding>,
    pub name: String,
}

#[derive(Default)]
pub struct Class {
    pub members: Vec<Member>,
    pub constrained: bool,
    pub entity: bool,
    /// Has an `id` and constraints on other members: elsewhere it may stand for a stored object named by its id.
    pub identified: bool,
    /// The fields whose getter carries `@Valid`, which a class below this one inherits.
    pub cascading_getters: Vec<String>,
    pub supers: Vec<String>,
    /// Two sources declare this name, so what it looks like is not known.
    pub ambiguous: bool,
}

pub fn marked(file: &SourceFile, scope: &FileScope, node: Node, wanted: &[&str]) -> bool {
    annotation_names(file, node)
        .iter()
        .any(|written| wanted.iter().any(|full| names(scope, written, full)))
}

/// Whether `@Valid` is written on the declaration or anywhere in its type, as in `List<@Valid Line>`.
fn cascades(file: &SourceFile, scope: &FileScope, member: Node) -> bool {
    let on_getter = modifiers(member)
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .any(|annotation| {
            let text = file.text_of(annotation);
            text.contains("onMethod") && text.contains("Valid")
        });
    if on_getter || marked(file, scope, member, &CASCADE) {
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
pub fn held(file: &SourceFile, resolver: &Resolver, kind: Node) -> Vec<String> {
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

/// The types an `extends` or `implements` clause names, not their type arguments.
fn supertypes(file: &SourceFile, resolver: &Resolver, clause: Node) -> Vec<String> {
    let listed = named_children(clause).into_iter().flat_map(|part| match part.kind() {
        "type_list" => named_children(part),
        _ => vec![part],
    });
    listed
        .filter_map(|kind| match kind.kind() {
            "generic_type" => named_children(kind).first().copied(),
            _ => Some(kind),
        })
        .filter_map(|kind| resolver.class_name(kind, file.text_of(kind)))
        .collect()
}

/// The field a getter reads, by its name.
fn read_by(file: &SourceFile, method: Node) -> Option<String> {
    let name = method.child_by_field_name("name").map(|name| file.text_of(name))?;
    let read = name.strip_prefix("get")?;
    let mut letters = read.chars();
    let first = letters.next()?.to_ascii_lowercase();
    Some(format!("{first}{}", letters.as_str()))
}

/// Whether an annotation keeps the field out of what is validated.
fn left_out(file: &SourceFile, member: Node) -> bool {
    let holder = modifiers(member);
    if has_modifier(member, "transient") {
        return true;
    }
    holder.map(children).unwrap_or_default().into_iter().any(|annotation| {
        let Some(written) = annotation.child_by_field_name("name").map(|name| file.text_of(name)) else {
            return false;
        };
        let name = written.rsplit('.').next().unwrap_or(written);
        let text = file.text_of(annotation);
        LEFT_OUT.contains(&name)
            || name == "JsonProperty" && text.contains("READ_ONLY")
            || name == "JsonIgnoreProperties" && text.contains('"')
    })
}

/// Whether the member carries a constraint that bean validation reads, with or without groups.
fn constrains(file: &SourceFile, scope: &FileScope, member: Node) -> Option<bool> {
    let read = match member.kind() {
        "formal_parameter" => true,
        "field_declaration" => !has_modifier(member, "static"),
        "method_declaration" => !has_modifier(member, "static") && is_getter(file, member),
        _ => false,
    };
    let constrained = read
        && annotation_names(file, member)
            .into_iter()
            .any(|written| constraint(scope, written).is_some());
    constrained.then(|| {
        let mut grouped = false;
        if let Some(holder) = modifiers(member) {
            walk(holder, |at| {
                let key = at.child_by_field_name("key").map(|key| file.text_of(key));
                grouped |= at.kind() == "element_value_pair" && key == Some("groups");
            });
        }
        grouped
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

pub fn class_of(file: &SourceFile, scope: &FileScope, resolver: &Resolver, node: Node) -> Class {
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
    for part in named_children(node) {
        if matches!(part.kind(), "superclass" | "super_interfaces" | "extends_interfaces") {
            class.supers.extend(supertypes(file, resolver, part));
        }
    }
    let getters: Vec<(String, Node)> = body
        .iter()
        .filter(|member| member.kind() == "method_declaration")
        .filter_map(|member| Some((read_by(file, *member)?, *member)))
        .collect();
    class.cascading_getters = getters
        .iter()
        .filter(|(_, at)| cascades(file, scope, *at))
        .map(|(name, _)| name.clone())
        .collect();
    let (mut has_id, mut constrained_beside_id, mut grouped) = (false, false, false);
    for member in components.iter().chain(&body) {
        has_id |= member_name(file, *member) == Some("id");
        if let Some(groups) = constrains(file, scope, *member) {
            class.constrained = true;
            grouped |= groups;
            constrained_beside_id |= member_name(file, *member) != Some("id");
        }
        if !matches!(member.kind(), "formal_parameter" | "field_declaration") || has_modifier(*member, "static") {
            continue;
        }
        let (Some(kind), Some(named)) = (member.child_by_field_name("type"), name_node(*member)) else {
            continue;
        };
        let name = file.text_of(named).to_string();
        let getter = getters.iter().find(|(read, _)| *read == name).map(|(_, at)| *at);
        let around = std::iter::once(*member).chain(getter);
        let setter = format!("set{name}");
        let set_left_out = body.iter().any(|at| {
            at.kind() == "method_declaration"
                && member_name(file, *at).is_some_and(|found| found.eq_ignore_ascii_case(&setter))
                && left_out(file, *at)
        });
        let cascaded = around.clone().any(|at| cascades(file, scope, at));
        let kept_out = set_left_out || around.clone().any(|at| left_out(file, at));
        let holds = held(file, resolver, kind);
        let open = (!cascaded && !kept_out && !holds.is_empty()).then(|| {
            let mut one = Vec::new();
            report(&mut one, file, named, super::nested::ID, String::new());
            one.pop()
        });
        let many = matches!(kind.kind(), "array_type" | "generic_type");
        class.members.push(Member {
            many,
            holds,
            cascaded,
            open: open.flatten(),
            name,
        });
    }
    // A group is only checked when asked for, which is not read.
    class.constrained &= !grouped;
    class.identified = has_id && constrained_beside_id;
    class
}
