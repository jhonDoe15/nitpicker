//! The classes whose member names are the form they are written in elsewhere: an enum that `valueOf` or `name()` turns
//! to and from text, and a class a Gson or Jackson mapper reads or writes, with the classes its fields hold.
use super::expr::Receiver;
use super::index::TypeIndex;
use super::model::{Type, flag};
use super::project::JavaProject;
use super::scope::{FileScope, Resolver};
use crate::engine::source::{SourceFile, walk};
use crate::java::Java;
use std::collections::HashSet;
use tree_sitter::Node;

const MAPPER_CALLS: [&str; 9] = [
    "fromJson",
    "toJson",
    "toJsonTree",
    "readValue",
    "writeValue",
    "writeValueAsString",
    "writeValueAsBytes",
    "convertValue",
    "treeToValue",
];
const MAPPERS: [&str; 2] = ["com.google.gson.", "com.fasterxml.jackson."];

const MENTIONS: [&str; 11] = [
    "valueOf",
    ".name()",
    "fromJson",
    "toJson",
    "toJsonTree",
    "readValue",
    "writeValue",
    "writeValueAsString",
    "writeValueAsBytes",
    "convertValue",
    "treeToValue",
];

pub(crate) fn add(kind: &Type, found: &mut HashSet<String>) {
    match kind {
        Type::Class(name, arguments) => {
            found.insert(name.clone());
            for argument in arguments {
                add(argument, found);
            }
        }
        Type::Array(element) | Type::Bounded(_, element) => add(element, found),
        _ => {}
    }
}

fn is_enum(index: &TypeIndex, name: &str) -> bool {
    index.from_source(name) && index.get(name).is_some_and(|info| info.flags & flag::ENUM != 0)
}

fn literal(resolver: &Resolver, node: Node) -> Option<Type> {
    (node.kind() == "class_literal")
        .then(|| node.named_child(0))
        .flatten()
        .and_then(|written| resolver.type_node(written))
}

fn mapped(resolver: &Resolver, call: Node, found: &mut HashSet<String>) {
    let Some(object) = call.child_by_field_name("object") else {
        return;
    };
    let owner = match resolver.receiver(object) {
        Some(Receiver::Value(kind)) => kind.name(),
        Some(Receiver::Static(name)) => name,
        None => return,
    };
    let Some(arguments) = call
        .child_by_field_name("arguments")
        .filter(|_| MAPPERS.iter().any(|start| owner.starts_with(start)))
    else {
        return;
    };
    for argument in crate::engine::source::named_children(arguments) {
        resolver.type_of(argument).iter().for_each(|kind| add(kind, found));
        walk(argument, |part| match part.kind() {
            "class_literal" => literal(resolver, part).iter().for_each(|kind| add(kind, found)),
            "object_creation_expression" => {
                let written = part
                    .child_by_field_name("type")
                    .and_then(|kind| resolver.type_node(kind));
                if let Some(kind) = &written {
                    add(kind, found);
                }
            }
            _ => {}
        });
    }
}

pub(crate) fn mapper_call(resolver: &Resolver, call: Node, found: &mut HashSet<String>) {
    let name = call.child_by_field_name("name").map(|name| resolver.file.text_of(name));
    if name.is_some_and(|name| MAPPER_CALLS.contains(&name)) {
        mapped(resolver, call, found);
    }
}

fn converted(resolver: &Resolver, call: Node, found: &mut HashSet<String>) {
    let index = resolver.index;
    let Some(name) = call.child_by_field_name("name").map(|name| resolver.file.text_of(name)) else {
        return;
    };
    let object = call.child_by_field_name("object");
    let arguments = call
        .child_by_field_name("arguments")
        .map_or_default(crate::engine::source::named_children);
    let owner = object.and_then(|object| resolver.receiver(object));
    match (name, owner) {
        ("valueOf", Some(Receiver::Static(owner))) if is_enum(index, &owner) => {
            found.insert(owner);
        }
        ("valueOf", Some(Receiver::Static(owner))) if owner == "java.lang.Enum" => {
            let named = arguments.first().and_then(|first| literal(resolver, *first));
            found.extend(named.map(|kind| kind.name()).filter(|name| is_enum(index, name)));
        }
        ("name", Some(Receiver::Value(kind))) if arguments.is_empty() && is_enum(index, &kind.name()) => {
            found.insert(kind.name());
        }
        (name, _) if MAPPER_CALLS.contains(&name) => mapped(resolver, call, found),
        _ => {}
    }
}

fn in_file(file: &SourceFile, scope: &FileScope, index: &TypeIndex) -> Vec<String> {
    let resolver = Resolver::new(index, file, scope);
    let mut found = HashSet::new();
    walk(file.tree.root_node(), |node| match node.kind() {
        "method_invocation" => converted(&resolver, node, &mut found),
        "method_reference" => {
            let parts = crate::engine::source::children(node);
            let is_value_of = parts.last().is_some_and(|last| file.text_of(*last) == "valueOf");
            let qualifier = parts.first().and_then(|first| resolver.type_node(*first));
            found.extend(
                qualifier
                    .map(|kind| kind.name())
                    .filter(|name| is_value_of && is_enum(index, name)),
            );
        }
        _ => {}
    });
    found.into_iter().collect()
}

/// The classes a source class holds in its fields, and its superclass, from the sources of the run.
pub(crate) fn held(index: &TypeIndex, name: &str) -> HashSet<String> {
    let mut found = HashSet::new();
    if let Some(info) = index.get(name).filter(|_| index.from_source(name)) {
        info.fields.iter().for_each(|field| add(&field.generic, &mut found));
        found.extend(info.superclass.clone());
    }
    found.retain(|held| index.from_source(held));
    found
}

/// The classes the run turns to or from text. The bodies of the run's files are blanked in the project, so the files
/// that spell one of the calls are parsed again, one at a time, the first time a name asks. The pass is sequential: it
/// runs inside the lock of a `OnceLock` that threads of the run's own pool wait on.
pub fn names(project: &JavaProject) -> &HashSet<String> {
    project.serialized.get_or_init(|| {
        let index = &project.index;
        let mut paths: Vec<&String> = project.sources.values().collect();
        paths.sort();
        paths.dedup();
        let mut found: HashSet<String> = HashSet::new();
        for path in paths {
            let path = std::path::PathBuf::from(path);
            let Some(text) = crate::engine::source::read_text_in(&path, project.encoding) else {
                continue;
            };
            if !MENTIONS.iter().any(|word| text.contains(word)) {
                continue;
            }
            if let Some(file) = crate::engine::runner::parse_in(&path, &Java, project.encoding) {
                found.extend(in_file(&file, &FileScope::of(&file), index));
            }
        }
        let mut pending: Vec<String> = found.iter().cloned().collect();
        while let Some(name) = pending.pop() {
            for next in held(index, &name) {
                if found.insert(next.clone()) {
                    pending.push(next);
                }
            }
        }
        found
    })
}
