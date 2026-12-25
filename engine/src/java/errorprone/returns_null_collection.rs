//! ReturnsNullCollection: a method with a collection return type that returns `null` without being `@Nullable`.
use super::Context;
use super::nullness_placement::method_nullness;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::nodes::sitter::ancestor_until;
use crate::engine::source::named_children;
use crate::java::types::model::Type;
use tree_sitter::Node;

const COLLECTIONS: [&str; 4] = [
    "java.util.Collection",
    "java.util.Map",
    "com.google.common.collect.Multimap",
    "com.google.common.collect.Table",
];

pub fn returns_null_collection(context: &Context, node: Node) {
    if node.tag() != "return_statement"
        || !named_children(node)
            .into_iter()
            .find(|value| !value.tag().ends_with("comment"))
            .is_some_and(|value| value.tag() == "null_literal")
    {
        return;
    }
    let Some(method) = ancestor_until(
        node,
        &["method_declaration"],
        &[
            "catch_clause",
            "lambda_expression",
            "constructor_declaration",
            "class_body",
            "program",
        ],
    ) else {
        return;
    };
    let Some(Type::Class(name, _)) = context.resolver.declared_type(method, None).map(|kind| kind.erased()) else {
        return;
    };
    let index = context.resolver.index;
    if !COLLECTIONS.iter().any(|known| index.is_subtype(&name, known)) || method_nullness(context, method) == Some(true)
    {
        return;
    }
    let message = "Method has a collection return type and returns {@code null} in some cases but does not annotate the method as @Nullable. See Effective Java 3rd Edition Item 54.";
    context.report("ReturnsNullCollection", node, node.start_byte(), message);
}
