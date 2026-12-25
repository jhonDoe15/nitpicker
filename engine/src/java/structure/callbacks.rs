//! The lambdas written in place as the argument of a list call. One counts as a level of nesting, like the loop it
//! replaces.
use super::{SourceFile, lambda_of, named_parts};
use tree_sitter::Node;

const LIST_CALLS: [&str; 17] = [
    "forEach",
    "forEachOrdered",
    "map",
    "mapToInt",
    "mapToLong",
    "mapToDouble",
    "mapToObj",
    "flatMap",
    "filter",
    "peek",
    "anyMatch",
    "allMatch",
    "noneMatch",
    "removeIf",
    "replaceAll",
    "ifPresent",
    "ifPresentOrElse",
];

pub fn list_callbacks<'t>(file: &SourceFile, node: Node<'t>) -> Vec<Node<'t>> {
    if node.kind() != "method_invocation" || node.child_by_field_name("object").is_none() {
        return Vec::new();
    }
    let name = node.child_by_field_name("name").map(|name| file.text_of(name));
    if !name.is_some_and(|name| LIST_CALLS.contains(&name)) {
        return Vec::new();
    }
    let arguments = node
        .child_by_field_name("arguments")
        .map(named_parts)
        .unwrap_or_default();
    arguments.into_iter().filter_map(lambda_of).collect()
}

pub fn is_list_callback(file: &SourceFile, lambda: Node) -> bool {
    let mut at = lambda;
    while let Some(parent) = at.parent() {
        match parent.kind() {
            "parenthesized_expression" | "cast_expression" => at = parent,
            "argument_list" => {
                return parent
                    .parent()
                    .is_some_and(|call| list_callbacks(file, call).contains(&lambda));
            }
            _ => return false,
        }
    }
    false
}
