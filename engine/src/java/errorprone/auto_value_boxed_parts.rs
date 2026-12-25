//! What AutoValueBoxedValues asks of declarations: types compared the way `isSameType` compares them, nullness
//! annotations as `NullnessAnnotations` reads them, and the declaration's own `@SuppressWarnings`.
use super::Context;
use super::nullness_placement::{annotations_in, nullable, relevant_ones, targets};
use crate::engine::source::{children, named_children};
use crate::java::helpers::modifiers;
use crate::java::types::model::{Type, target};
use crate::java::types::scope::{declared_name, type_parameter};
use tree_sitter::Node;

/// A type with each type variable named by the declaration it stands for, so that two variables of one name from
/// different declarations differ, as `isSameType` sees them.
pub(super) fn shape(context: &Context, at: Node, kind: &Type) -> String {
    match kind {
        Type::Variable(name) => match type_parameter(context.file, at, name) {
            Some(declared) => format!("{name}@{}", declared.id()),
            None => format!("{name}@?"),
        },
        Type::Class(name, arguments) if !arguments.is_empty() => {
            let shown: Vec<String> = arguments.iter().map(|argument| shape(context, at, argument)).collect();
            format!("{name}<{}>", shown.join(","))
        }
        Type::Array(element) => format!("{}[]", shape(context, at, element)),
        Type::Bounded(upper, bound) => format!("?{upper}{}", shape(context, at, bound)),
        other => other.name(),
    }
}

pub(super) fn written_shape(context: &Context, kind: Node) -> Option<String> {
    let found = context.resolver.written(kind, true)?;
    Some(shape(context, kind, &found))
}

/// `getType(classTree)`: the class with its own type parameters as arguments.
pub(super) fn class_shape(context: &Context, class: Node) -> Option<String> {
    let name = declared_name(context.file, context.resolver.scope, class)?;
    let parameters = class
        .child_by_field_name("type_parameters")
        .map(named_children)
        .unwrap_or_default();
    let arguments: Vec<Type> = parameters
        .iter()
        .filter_map(|parameter| {
            children(*parameter)
                .into_iter()
                .find(|part| matches!(part.kind(), "type_identifier" | "identifier"))
        })
        .map(|name| Type::Variable(context.text(name).to_string()))
        .collect();
    Some(shape(context, class, &Type::Class(name, arguments)))
}

/// `NullnessAnnotations.fromAnnotationsOn(symbol) == NULLABLE` for a method or a parameter: the type annotations
/// first, then the declaration ones; among several relevant ones a non-null one wins.
pub(super) fn nullable_declaration(context: &Context, declaration: Node, element: u16) -> bool {
    let (mut on_type, mut on_declaration) = (Vec::new(), Vec::new());
    for holder in modifiers(declaration)
        .into_iter()
        .chain((declaration.kind() == "method_declaration").then_some(declaration))
    {
        for annotation in annotations_in(context, holder) {
            let bits = targets(context, &annotation);
            if bits.is_some_and(|bits| bits & target::bit("TYPE_USE") != 0) {
                on_type.push(annotation.clone());
            }
            if bits.is_none_or(|bits| bits & element != 0 || bits & target::bit("TYPE_USE") == 0) {
                on_declaration.push(annotation);
            }
        }
    }
    let mut written = declaration.child_by_field_name("type");
    while let Some(kind) = written.filter(|kind| {
        matches!(
            kind.kind(),
            "generic_type" | "annotated_type" | "scoped_type_identifier"
        )
    }) {
        on_type.extend(annotations_in(context, kind));
        written = (kind.kind() != "annotated_type")
            .then(|| named_children(kind).into_iter().next())
            .flatten();
    }
    [on_type, on_declaration]
        .iter()
        .find_map(|marks| {
            let found = relevant_ones(marks);
            (!found.is_empty()).then(|| found.iter().all(|mark| nullable(mark.simple())))
        })
        .unwrap_or(false)
}

/// `@SuppressWarnings` values written as something other than string literals, such as a constant, which the
/// engine does not read.
fn unread_suppression(context: &Context, declaration: Node) -> bool {
    let annotations = modifiers(declaration).map(children).unwrap_or_default();
    annotations
        .into_iter()
        .filter(|part| part.kind() == "annotation")
        .any(|annotation| {
            let name = annotation
                .child_by_field_name("name")
                .map_or("", |name| context.text(name));
            let Some(arguments) = annotation.child_by_field_name("arguments") else {
                return false;
            };
            matches!(name, "SuppressWarnings" | "java.lang.SuppressWarnings")
                && named_children(arguments).into_iter().any(|argument| {
                    let value = if argument.kind() == "element_value_pair" {
                        argument.child_by_field_name("value")
                    } else {
                        Some(argument)
                    };
                    value.is_none_or(|value| match value.kind() {
                        "string_literal" | "line_comment" | "block_comment" => false,
                        "element_value_array_initializer" => named_children(value)
                            .into_iter()
                            .any(|item| !matches!(item.kind(), "string_literal" | "line_comment" | "block_comment")),
                        _ => true,
                    })
                })
        })
}

/// `isSuppressed(tree, state)`: the declaration's own `@SuppressWarnings`, not those around it. `None` when the
/// engine cannot read it.
pub(super) fn suppressed_here(context: &Context, declaration: Node) -> Option<bool> {
    if unread_suppression(context, declaration) {
        return None;
    }
    Some(
        context
            .suppress_strings(declaration)
            .iter()
            .any(|name| name == "AutoValueBoxedValues"),
    )
}
