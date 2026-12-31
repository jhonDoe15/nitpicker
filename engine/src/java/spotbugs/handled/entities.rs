//! SpringEntityLeakDetector: a request mapping method that returns a persistence class (ENTITY_LEAK) or takes one as
//! a parameter (ENTITY_MASS_ASSIGNMENT), alone, in an array or as a type argument; a wildcard's bound and a type
//! variable do not count. A persistence class, or a superclass of it, carries the `Entity` annotation of
//! `javax.persistence` or `jakarta.persistence`, or MongoDB's `Document`. JDO's `PersistenceCapable` was measured
//! not to make one.
use super::super::Context;
use super::super::idioms::Compiled;
use super::super::methods::method_line;
use super::{Found, mapped, named};
use crate::engine::source::{children, named_children};
use tree_sitter::Node;

const LEAK: &str = "ENTITY_LEAK";
const ASSIGNED: &str = "ENTITY_MASS_ASSIGNMENT";
pub const PATTERNS: &[&str] = &[LEAK, ASSIGNED];
pub const MARKS: &[&str] = &["Mapping"];

const ENTITIES: &[&str] = &[
    "javax.persistence.Entity",
    "jakarta.persistence.Entity",
    "org.springframework.data.mongodb.core.mapping.Document",
];

fn entity(context: &Context, class: &str) -> bool {
    let index = context.resolver.index;
    let above = index.superclasses(class);
    std::iter::once(class)
        .chain(above.iter().map(String::as_str))
        .filter_map(|name| index.get(name))
        .any(|info| {
            info.class_annotations
                .iter()
                .any(|written| ENTITIES.iter().any(|name| named(written, name)))
        })
}

fn holds(context: &Context, method: Node, kind: Node) -> bool {
    match kind.kind() {
        "wildcard" => false,
        "type_identifier" | "scoped_type_identifier" => context
            .resolver
            .class_name(method, context.text(kind))
            .is_some_and(|class| entity(context, &class)),
        _ => children(kind).into_iter().any(|part| holds(context, method, part)),
    }
}

pub fn check<'a>(context: &Context<'a>, method: &Compiled<'a>, found: &mut Vec<Found<'a>>) {
    let declaration = method.member;
    if method.lambda || !mapped(context, declaration) {
        return;
    }
    let line = match method_line(context, declaration) {
        0 => declaration
            .child_by_field_name("name")
            .map_or(0, |name| context.line(name)),
        line => line,
    };
    let returned = declaration.child_by_field_name("type");
    if returned.is_some_and(|kind| holds(context, declaration, kind)) {
        let message =
            "Unexpected property could be leaked because a persistence class is directly exposed to the client";
        found.push(Found::new(LEAK, declaration, line, message));
    }
    let parameters = declaration
        .child_by_field_name("parameters")
        .map_or_default(named_children);
    let taken = parameters.into_iter().any(|parameter| {
        let kind = parameter.child_by_field_name("type").or_else(|| {
            named_children(parameter)
                .into_iter()
                .find(|part| part.kind() != "modifiers" && part.kind() != "variable_declarator")
        });
        kind.is_some_and(|kind| holds(context, declaration, kind))
    });
    if taken {
        let message = "Persistent objects as MVC parameter could allow attacker to set fields that the developer \
                       never intended to be set via request parameters.";
        found.push(Found::new(ASSIGNED, declaration, line, message));
    }
}
