//! Which nodes start a body, what surrounds them and whether they are checked.
use super::super::super::Context;
use super::super::annotated_packages;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, parent};
use crate::java::types::model::flag;
use tree_sitter::Node;

/// The body to analyse for a node that starts one, and where its parameters are.
pub fn unit(node: Node<'_>) -> Option<(Node<'_>, Option<Node<'_>>)> {
    match node.tag() {
        "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" | "lambda_expression" => {
            Some((
                node.child_by_field_name("body")?,
                node.child_by_field_name("parameters"),
            ))
        }
        "enum_constant" => Some((node.child_by_field_name("arguments")?, None)),
        "static_initializer" => Some((children(node).into_iter().find(|part| part.kind() == "block")?, None)),
        "block"
            if parent(node).is_some_and(|above| matches!(above.kind(), "class_body" | "enum_body_declarations")) =>
        {
            Some((node, None))
        }
        "variable_declarator"
            if parent(node)
                .is_some_and(|above| matches!(above.kind(), "field_declaration" | "constant_declaration")) =>
        {
            Some((node.child_by_field_name("value")?, None))
        }
        _ => None,
    }
}

/// The node whose recorded facts a body starts from: the lambda itself, or the class inside a method that holds it.
pub fn surroundings(node: Node) -> Option<usize> {
    if node.kind() == "lambda_expression" {
        return Some(node.id());
    }
    let mut current = parent(node);
    while let Some(at) = current {
        match at.kind() {
            "class_body" => match parent(at) {
                Some(above) if above.kind() == "object_creation_expression" => return Some(above.id()),
                Some(above)
                    if parent(above).is_some_and(|outer| {
                        !matches!(
                            outer.kind(),
                            "class_body" | "program" | "interface_body" | "enum_body_declarations"
                        )
                    }) =>
                {
                    return Some(above.id());
                }
                _ => return None,
            },
            "interface_body" | "enum_body" | "annotation_type_body" => return None,
            _ => current = parent(at),
        }
    }
    None
}

/// Whether the nearest `@NullMarked` or `@NullUnmarked` around a node is the second, on the code or else on
/// its package: such code is not checked.
pub fn unmarked(context: &Context, node: Node) -> bool {
    let mut current = Some(node);
    while let Some(at) = current {
        let names = crate::java::helpers::annotation_names(context.file, at);
        let last = |name: &&str| name.rsplit('.').next().unwrap_or_default().to_string();
        if names.iter().any(|name| last(name) == "NullUnmarked") {
            return true;
        }
        if names.iter().any(|name| last(name) == "NullMarked") {
            return false;
        }
        current = parent(at);
    }
    let package = context.resolver.scope.package.as_str();
    let packages = annotated_packages(context);
    let listed = packages.is_empty()
        || packages.iter().any(|one| {
            package
                .strip_prefix(one.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        });
    let on_package = context
        .resolver
        .index
        .get(&format!("{package}.package-info"))
        .map_or(0, |info| info.flags);
    on_package & flag::NULL_UNMARKED != 0 || !listed && on_package & flag::NULL_MARKED == 0
}
