//! IdentifierName: names that are the written form of a value, which a rename would change: the constants of an enum
//! that `valueOf` or `name()` reads or writes as text, and the public fields of a class a Gson or Jackson mapper binds.
use super::Context;
use crate::engine::source::{ancestor, children, parent};
use crate::java::helpers::has_modifier;
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

const MAPPER_ANNOTATIONS: [&str; 2] = ["com.fasterxml.jackson.annotation.", "com.google.gson.annotations."];
const NAMING_ANNOTATIONS: [&str; 3] = [
    "com.google.gson.annotations.SerializedName",
    "com.fasterxml.jackson.annotation.JsonProperty",
    "com.fasterxml.jackson.annotation.JsonAlias",
];
const TYPES: [&str; 2] = ["class_declaration", "enum_declaration"];

fn mapper_annotation(context: &Context, holder: Node) -> bool {
    context
        .resolver
        .annotation_names(holder)
        .iter()
        .any(|name| MAPPER_ANNOTATIONS.iter().any(|start| name.starts_with(start)))
}

/// The class carries a Jackson or Gson annotation, or one of its fields does.
fn annotated_for_mapper(context: &Context, class: Node) -> bool {
    let fields = class.child_by_field_name("body").map(children).unwrap_or_default();
    mapper_annotation(context, class)
        || fields
            .into_iter()
            .filter(|member| member.kind() == "field_declaration")
            .any(|field| mapper_annotation(context, field))
}

/// An enum constant of an enum the run turns to or from text, or a public field of a class a mapper binds, unless the
/// field names its written form itself: renaming it is safe.
pub(super) fn is_serialized_name(context: &Context, matched: Node) -> bool {
    let bound = |owner: &str| crate::java::types::serialized::names(context.project).contains(owner);
    let owner = || enclosing_type(context.file, context.resolver.scope, matched);
    if matched.kind() == "enum_constant" {
        return owner().is_some_and(|owner| bound(&owner));
    }
    let Some(field) = parent(matched).filter(|holder| {
        holder.kind() == "field_declaration" && has_modifier(*holder, "public") && !has_modifier(*holder, "static")
    }) else {
        return false;
    };
    if context
        .resolver
        .annotation_names(field)
        .iter()
        .any(|name| NAMING_ANNOTATIONS.contains(&name.as_str()))
    {
        return false;
    }
    ancestor(field, &TYPES).is_some_and(|class| annotated_for_mapper(context, class))
        || owner().is_some_and(|owner| bound(&owner))
}
