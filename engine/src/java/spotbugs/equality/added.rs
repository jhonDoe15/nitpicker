//! Added fields that cannot tell two instances apart, or that a persistent class keeps out of its identity on purpose.
use super::super::{Context, classes::Shape};
use crate::engine::source::named_children;
use crate::java::helpers::{declarators, has_modifier, modifiers};
use crate::java::types::model::ClassInfo;
use tree_sitter::Node;

const PERSISTENCE: [&str; 2] = ["javax.persistence.", "jakarta.persistence."];

fn annotated(names: &[String], simple: &str) -> bool {
    names.iter().any(|name| {
        PERSISTENCE
            .iter()
            .any(|prefix| name.strip_prefix(prefix) == Some(simple))
    })
}

/// A literal, a `static final` constant, or operators over them.
fn compile_time(context: &Context, value: Node) -> bool {
    match value.kind() {
        "true" | "false" => true,
        "identifier" | "field_access" => context.resolver.constant_field(value),
        "parenthesized_expression" | "unary_expression" | "binary_expression" | "ternary_expression" => {
            named_children(value)
                .into_iter()
                .all(|part| compile_time(context, part))
        }
        kind => kind.ends_with("_literal") && kind != "null_literal",
    }
}

/// A `final` field set to a compile-time constant where it is declared (#4239).
fn constant(context: &Context, field: Node) -> bool {
    has_modifier(field, "final")
        && declarators(field).into_iter().all(|declarator| {
            declarator
                .child_by_field_name("value")
                .is_some_and(|value| compile_time(context, value))
        })
}

/// An association back to an owner, or a field the database never sees (#4044).
fn back_reference(context: &Context, own: &str, field: Node) -> bool {
    let mapped_by = || modifiers(field).is_some_and(|written| context.text(written).contains("mappedBy"));
    declarators(field).into_iter().all(|declarator| {
        let name = declarator
            .child_by_field_name("name")
            .map(|name| context.text(name))
            .unwrap_or_default();
        context.resolver.index.field(own, name).is_some_and(|(_, found)| {
            let marked = |simple: &str| annotated(&found.annotations, simple);
            marked("ManyToOne") || marked("Transient") || marked("OneToOne") && mapped_by()
        })
    })
}

/// Whether every instance field the class adds leaves the inherited `equals` right.
pub fn harmless(context: &Context, shape: &Shape, fields: &[Node], declaring: &ClassInfo) -> bool {
    let persistent = |info: &ClassInfo| {
        ["Entity", "MappedSuperclass"]
            .iter()
            .any(|kind| annotated(&info.class_annotations, kind))
    };
    let entity = context.resolver.index.get(&shape.own).is_some_and(persistent) && persistent(declaring);
    fields
        .iter()
        .all(|field| constant(context, *field) || entity && back_reference(context, &shape.own, *field))
}
