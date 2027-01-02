//! What the hardened engine takes to give a field its value beside the stores SpotBugs sees: a lookup of the field by
//! its name, a framework that fills the objects of the class, and class files of another language next to the sources.
use super::super::{Context, hardened};
use super::settle::{Key, binary};
use super::unset::Unset;
use crate::java::helpers::arguments;
use crate::java::types::classfile::ParameterNames;
use crate::java::types::compiled;
use crate::java::types::expr::Receiver;
use crate::java::types::index::TypeIndex;
use crate::java::types::project::JavaProject;
use crate::java::types::serialized;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// The JDK methods that look a field up by its name to write it.
const LOOKUPS: &[&str] = &[
    "findSetter",
    "findVarHandle",
    "getDeclaredField",
    "getField",
    "newUpdater",
];

/// The static methods of utility classes that set a field of an object by its name.
const SETTERS: &[&str] = &["setField", "writeDeclaredField", "writeField"];

/// The packages of the annotations on classes whose objects a framework fills through their fields.
const FILLERS: &[&str] = &[
    "com.fasterxml.jackson.",
    "jakarta.persistence.",
    "jakarta.xml.bind.",
    "javax.persistence.",
    "javax.xml.bind.",
    "org.springframework.boot.context.properties.",
    "org.springframework.data.",
    "picocli.",
];

/// The field names a call hands to a lookup by name, which may then set the field: one of the JDK's, or any call that
/// is given a class literal beside the name, and the static methods of utility classes.
pub fn looked_up(context: &Context, call: Node) -> Vec<String> {
    let given = arguments(call);
    let class = given.iter().any(|value| value.kind() == "class_literal");
    let listed = || {
        let name = call.child_by_field_name("name").map_or("", |name| context.text(name));
        LOOKUPS.contains(&name) && jdk(context, call) || SETTERS.contains(&name) && utility(context, call)
    };
    if given.is_empty() || !(class || listed()) {
        return Vec::new();
    }
    given
        .into_iter()
        .filter_map(|value| context.resolver.constant_string(value))
        .collect()
}

/// Whether the call is a static one of a named class, or on something that is not known.
fn utility(context: &Context, call: Node) -> bool {
    let object = call.child_by_field_name("object");
    let on = object.map(|object| context.resolver.receiver(object));
    matches!(on, Some(None | Some(Receiver::Static(_))))
}

/// Whether the call is on an object of the JDK, or of a type that is not known.
fn jdk(context: &Context, call: Node) -> bool {
    let on = call
        .child_by_field_name("object")
        .and_then(|object| context.resolver.receiver(object));
    on.is_none_or(|on| {
        let owner = match on {
            Receiver::Static(name) => name,
            Receiver::Value(kind) => kind.erased().name(),
        };
        owner.starts_with("java.")
    })
}

/// The classes of the file whose objects a framework fills, by an annotation on the class.
pub fn annotated(context: &Context) -> Vec<String> {
    let fills = |name: &String| FILLERS.iter().any(|package| name.starts_with(package));
    let classes = context.classes.iter();
    classes
        .filter(|(_, node)| context.resolver.annotation_names(**node).iter().any(fills))
        .map(|(class, _)| class.clone())
        .collect()
}

/// The fields among `unset` that code in the class folders on the class path stores into.
fn stored_compiled(project: &JavaProject, unset: &HashMap<Key, Unset>) -> HashSet<Key> {
    let index: &TypeIndex = &project.index;
    let wanted: HashMap<(String, &str), &Key> = unset
        .keys()
        .map(|key| ((binary(index, &key.0), key.1.as_str()), key))
        .collect();
    let classes = compiled::read(&project.class_folders, ParameterNames::of(&project.request));
    let methods = classes.values().flat_map(|class| &class.methods);
    methods
        .flat_map(|method| &method.accesses)
        .filter(|access| access.store)
        .filter_map(|access| wanted.get(&(access.owner.clone(), access.name.as_str())))
        .map(|key| (*key).clone())
        .collect()
}

/// The fields nothing gives a value, in the hardened engine: `unset` without those filled in a way SpotBugs does not
/// see.
pub fn left_unset(
    project: &JavaProject,
    annotated: &HashSet<String>,
    mut unset: HashMap<Key, Unset>,
) -> HashMap<Key, Unset> {
    if !hardened() || unset.is_empty() {
        return unset;
    }
    unset.retain(|(class, _), _| !annotated.contains(class));
    if !unset.is_empty() {
        let mapped = serialized::names(project);
        unset.retain(|(class, _), _| !mapped.contains(class));
    }
    if !unset.is_empty() && !project.class_folders.is_empty() {
        let stored = stored_compiled(project, &unset);
        unset.retain(|key, _| !stored.contains(key));
    }
    unset
}
