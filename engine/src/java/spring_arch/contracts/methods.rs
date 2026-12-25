//! `ContractMethods.java`: the public methods a class offers as its contract, without the members a compiler
//! generates (record accessors, Kotlin data class members and property accessors) and without overrides of a library
//! method.
use super::super::world::{self, ACC_SYNTHETIC};
use super::super::{Classes, signature};
use crate::java::types::compiled::{ACC_PUBLIC, CompiledClass, CompiledMethod, Value};
use std::collections::HashSet;

const RECORD: &str = "java.lang.Record";
const KOTLIN_METADATA: &str = "kotlin.Metadata";
const BEAN: &str = "org.springframework.context.annotation.Bean";
const ACC_BRIDGE: u16 = 0x0040;
const ACC_INTERFACE: u16 = 0x0200;

/// `Contracts.publicMethods`: public methods that are not synthetic, bridges, `$` names or `@Bean` factories.
pub fn public_methods<'a>(classes: &'a Classes, class: &'a CompiledClass) -> impl Iterator<Item = &'a CompiledMethod> {
    world::methods(class).filter(move |method| {
        method.access & ACC_PUBLIC != 0
            && method.access & (ACC_SYNTHETIC | ACC_BRIDGE) == 0
            && !method.name.contains('$')
            && !classes.meta_in(&method.annotations, BEAN)
    })
}

/// The contract methods of a class of the run.
pub fn of<'a>(classes: &'a Classes, name: &str, class: &'a CompiledClass) -> Vec<&'a CompiledMethod> {
    let kotlin = kotlin_names(classes, class);
    let library = library_methods(classes, name);
    public_methods(classes, class)
        .filter(|method| !generated(class, kotlin.as_ref(), method))
        .filter(|method| !library.contains(&(method.name.clone(), arity(method))))
        .collect()
}

fn arity(method: &CompiledMethod) -> usize {
    signature::method(&method.descriptor).map_or(0, |found| found.arguments.len())
}

fn generated(class: &CompiledClass, kotlin: Option<&HashSet<String>>, method: &CompiledMethod) -> bool {
    record_accessor(class, method)
        || data_class_member(class, kotlin, method)
        || property_accessor(class, kotlin, method)
}

fn has_field(class: &CompiledClass, name: &str) -> bool {
    class.fields.iter().any(|field| field.name == name)
}

fn record_accessor(class: &CompiledClass, method: &CompiledMethod) -> bool {
    let record = class.access & ACC_INTERFACE == 0 && class.superclass.as_deref() == Some(RECORD);
    record && arity(method) == 0 && has_field(class, &method.name)
}

fn data_class_member(class: &CompiledClass, kotlin: Option<&HashSet<String>>, method: &CompiledMethod) -> bool {
    let name = &method.name;
    let numbered = |rest: &str| !rest.is_empty() && rest.bytes().all(|digit| digit.is_ascii_digit());
    let member = name == "copy" || name.strip_prefix("component").is_some_and(numbered);
    member
        && kotlin.is_some()
        && ["component1", "copy", "copy$default"]
            .iter()
            .all(|wanted| world::methods(class).any(|found| found.name == *wanted))
}

fn property_accessor(class: &CompiledClass, kotlin: Option<&HashSet<String>>, method: &CompiledMethod) -> bool {
    let Some(kotlin) = kotlin else { return false };
    let name = method.name.as_str();
    let split = ["get", "is", "set"]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix).map(|rest| (*prefix, rest)));
    let Some((prefix, rest)) = split else { return false };
    if !rest.starts_with(|first: char| first.is_ascii_uppercase())
        || rest.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])
    {
        return false;
    }
    if arity(method) != usize::from(prefix == "set") {
        return false;
    }
    let property = format!("{}{}", rest[..1].to_ascii_lowercase(), &rest[1..]);
    kotlin.contains(&property) || kotlin.contains(&format!("is{rest}")) || has_field(class, &property)
}

/// The `d2` strings of `@kotlin.Metadata`; none without the annotation. When the class file leaves `d2` out, ArchUnit
/// reads its default from the annotation's class (Kotlin's is the empty list); without that class there is none. An
/// empty `d2` is typed as a string array only through that class too.
fn kotlin_names(classes: &Classes, class: &CompiledClass) -> Option<HashSet<String>> {
    let metadata = class
        .annotation_values
        .iter()
        .find(|annotation| annotation.name == KOTLIN_METADATA)?;
    let written = metadata
        .elements
        .iter()
        .find(|(name, _)| name == "d2")
        .map(|(_, value)| value);
    let Some(written) = written.filter(|value| !matches!(value, Value::Array(values) if values.is_empty())) else {
        let declared = classes
            .class(KOTLIN_METADATA)
            .is_some_and(|annotation| world::methods(annotation).any(|method| method.name == "d2"));
        return declared.then(HashSet::new);
    };
    let Value::Array(values) = written else { return None };
    Some(
        values
            .iter()
            .filter_map(|value| {
                if let Value::Text(text) = value {
                    Some(text.clone())
                } else {
                    None
                }
            })
            .collect(),
    )
}

/// The name and arity of every method of the class's supertypes that the run does not hold.
fn library_methods(classes: &Classes, name: &str) -> HashSet<(String, usize)> {
    let mut found = HashSet::new();
    for supertype in supertypes(classes, name)
        .iter()
        .filter(|supertype| !classes.main.contains_key(*supertype))
    {
        let Some(class) = classes.class(supertype) else {
            continue;
        };
        found.extend(world::methods(class).map(|method| (method.name.clone(), arity(method))));
    }
    found
}

/// ArchUnit's `getAllRawSuperclasses` and `getAllRawInterfaces`; an interface's superclass is `Object`, as its class
/// file says.
fn supertypes(classes: &Classes, name: &str) -> Vec<String> {
    let mut chain = Vec::new();
    let mut current = classes.class(name).and_then(|class| class.superclass.clone());
    let mut seen = HashSet::new();
    while let Some(next) = current.filter(|next| seen.insert(next.clone())) {
        current = classes.class(&next).and_then(|class| class.superclass.clone());
        chain.push(next);
    }
    let mut pending: Vec<String> = std::iter::once(name.to_string()).chain(chain.iter().cloned()).collect();
    let mut found = chain;
    let mut interfaces = HashSet::new();
    while let Some(current) = pending.pop() {
        let Some(class) = classes.class(&current) else { continue };
        for interface in &class.interfaces {
            if interfaces.insert(interface.clone()) {
                found.push(interface.clone());
                pending.push(interface.clone());
            }
        }
    }
    found
}
