//! `web/JacksonProperties.java`: which members of a class Jackson binds from a request.
use super::super::super::Classes;
use super::{ACC_SYNTHETIC, declared_methods};
use crate::java::types::compiled::{Annotation, CompiledClass, CompiledField, CompiledMethod, Value};

const JACKSON: &str = "com.fasterxml.jackson.annotation.";
const DESERIALIZERS: [&str; 2] = [
    "com.fasterxml.jackson.databind.annotation.JsonDeserialize",
    "tools.jackson.databind.annotation.JsonDeserialize",
];
const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;
const ACC_TRANSIENT: u16 = 0x0080;
const RECORD: &str = "java.lang.Record";

fn values<'a>(annotations: &'a [Annotation], annotation: &str) -> Option<&'a Annotation> {
    annotations.iter().find(|found| found.name == annotation)
}

/// `JacksonProperties.isEnabled`: annotated, with the switch not written as `false`.
fn enabled(annotations: &[Annotation], annotation: &str, switch: &str) -> bool {
    values(annotations, annotation).is_some_and(|found| {
        !found
            .elements
            .iter()
            .any(|(name, value)| name == switch && *value == Value::Boolean(false))
    })
}

/// `JacksonProperties.isBound`: Jackson binds the field from a request.
pub fn is_bound_field(classes: &Classes, owner: &str, class: &CompiledClass, field: &CompiledField) -> bool {
    let accessors = accessors(class, &field.name);
    let visible = field.access & ACC_PUBLIC != 0
        || class.superclass.as_deref() == Some(RECORD)
        || !accessors.is_empty()
        || classes.annotated(owner, &format!("{JACKSON}JsonAutoDetect"))
        || field.annotations.iter().any(|found| found.starts_with(JACKSON));
    let ignore = format!("{JACKSON}JsonIgnore");
    let read_only = values(&field.annotation_values, &format!("{JACKSON}JsonProperty")).is_some_and(|property| {
        property.elements.iter().any(|(name, value)| {
            name == "access" && matches!(value, Value::Enum(_, constant) if constant == "READ_ONLY")
        })
    });
    field.access & (ACC_STATIC | ACC_TRANSIENT | ACC_SYNTHETIC) == 0
        && visible
        && !enabled(&field.annotation_values, &ignore, "value")
        && !accessors
            .iter()
            .any(|accessor| enabled(&accessor.annotation_values, &ignore, "value"))
        && !ignored_by_owner(class, &field.name)
        && !DESERIALIZERS
            .iter()
            .any(|deserializer| field.annotations.iter().any(|found| found == deserializer))
        && !read_only
}

fn accessors<'a>(class: &'a CompiledClass, field: &str) -> Vec<&'a CompiledMethod> {
    let mut letters = field.chars();
    let capitalized = letters.next().map_or_else(String::new, |first| {
        let upper: Vec<char> = first.to_uppercase().collect();
        let first = if upper.len() == 1 { upper[0] } else { first };
        std::iter::once(first).chain(letters).collect()
    });
    let names: Vec<String> = ["", "get", "is", "set"]
        .iter()
        .map(|prefix| format!("{prefix}{capitalized}"))
        .collect();
    declared_methods(class)
        .filter(|method| method.access & ACC_STATIC == 0 && (method.name == field || names.contains(&method.name)))
        .collect()
}

fn ignored_by_owner(class: &CompiledClass, field: &str) -> bool {
    let ignored = values(&class.annotation_values, &format!("{JACKSON}JsonIgnoreProperties"));
    let listed = ignored.and_then(|found| found.elements.iter().find(|(name, _)| name == "value"));
    matches!(listed, Some((_, Value::Array(names))) if names.contains(&Value::Text(field.to_string())))
}

/// The member collects the properties no other member binds.
pub fn collects_unknown(annotations: &[Annotation]) -> bool {
    enabled(annotations, &format!("{JACKSON}JsonAnySetter"), "enabled")
}
