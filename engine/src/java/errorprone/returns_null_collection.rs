//! ReturnsNullCollection: a method with a collection return type that returns `null` without being `@Nullable`.
use super::Context;
use super::nullness_placement::method_nullness;
use crate::engine::source::{named_children, parent};
use crate::java::types::model::Type;
use tree_sitter::Node;

const COLLECTIONS: [&str; 4] = ["java.util.Collection", "java.util.Map", "com.google.common.collect.Multimap", "com.google.common.collect.Table"];

/// Error Prone's `while (leaf instanceof StatementTree)` walk from a `return null;`: the enclosing method, or nothing when
/// a catch clause (not a statement in javac), lambda, constructor, class body or the file comes first.
fn enclosing_method(node: Node) -> Option<Node> {
    let mut current = parent(node);
    while let Some(above) = current {
        match above.kind() {
            "method_declaration" => return Some(above),
            "catch_clause" | "lambda_expression" | "constructor_declaration" | "class_body" | "program" => return None,
            _ => current = parent(above),
        }
    }
    None
}

pub fn returns_null_collection(context: &Context, node: Node) {
    if node.kind() != "return_statement" || !named_children(node).into_iter().find(|value| !value.kind().ends_with("comment")).is_some_and(|value| value.kind() == "null_literal") {
        return;
    }
    let Some(method) = enclosing_method(node) else { return };
    let Some(Type::Class(name, _)) = context.resolver.declared_type(method, None).map(|kind| kind.erased()) else { return };
    let index = context.resolver.index;
    if !COLLECTIONS.iter().any(|known| index.is_subtype(&name, known)) || method_nullness(context, method) == Some(true) {
        return;
    }
    let message = "Method has a collection return type and returns {@code null} in some cases but does not annotate the method as @Nullable. See Effective Java 3rd Edition Item 54.";
    context.report("ReturnsNullCollection", node, node.start_byte(), message);
}
