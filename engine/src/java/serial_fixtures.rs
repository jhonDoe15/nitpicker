//! Test-source types that a serializer call takes or returns: their odd member names are the input under test, so the
//! naming checks do not judge them.
use super::fields::Fields;
use super::helpers::declarators;
use crate::engine::source::{SourceFile, walk};
use std::collections::HashSet;
use tree_sitter::Node;

#[cfg(test)]
mod tests;

const SERIALIZER_CALLS: [&str; 10] = [
    "writeValueAsString",
    "writeValueAsBytes",
    "writeValue",
    "readValue",
    "convertValue",
    "toJson",
    "fromJson",
    "toJsonString",
    "serialize",
    "deserialize",
];

/// The 1-based inclusive line ranges of the types declared in a test source that a serializer call names, by type or
/// by a variable of the type. A file outside a test source has none.
pub fn line_ranges(file: &SourceFile) -> Vec<(usize, usize)> {
    if !is_test_source(&file.path) {
        return Vec::new();
    }
    let mut types: Vec<(String, Node)> = Vec::new();
    let mut variables: Vec<(String, String)> = Vec::new();
    let mut arguments: Vec<Node> = Vec::new();
    walk(file.tree.root_node(), |node| match node.kind() {
        "class_declaration" | "record_declaration" => {
            if let Some(name) = node.field("name") {
                types.push((file.text_of(name).to_string(), node));
            }
        }
        "local_variable_declaration" | "field_declaration" => {
            if let Some(kind) = node.field("type") {
                for declarator in declarators(node) {
                    if let Some(name) = declarator.field("name") {
                        variables.push((file.text_of(name).to_string(), file.text_of(kind).to_string()));
                    }
                }
            }
        }
        "formal_parameter" => {
            if let (Some(kind), Some(name)) = (node.field("type"), node.field("name")) {
                variables.push((file.text_of(name).to_string(), file.text_of(kind).to_string()));
            }
        }
        "method_invocation" => {
            if let (Some(name), Some(args)) = (node.field("name"), node.field("arguments")) {
                if SERIALIZER_CALLS.contains(&file.text_of(name)) {
                    arguments.push(args);
                }
            }
        }
        _ => {}
    });
    let mut used = HashSet::new();
    for args in arguments {
        walk(args, |node| {
            if matches!(node.kind(), "identifier" | "type_identifier") {
                used.insert(file.text_of(node).to_string());
            }
        });
    }
    types
        .into_iter()
        .filter(|(name, _)| {
            used.contains(name)
                || variables.iter().any(|(variable, kind)| kind == name && used.contains(variable))
        })
        .map(|(_, node)| (file.line(node), node.end_position().row + 1))
        .collect()
}

pub fn within(ranges: &[(usize, usize)], line: usize) -> bool {
    ranges.iter().any(|&(first, last)| (first..=last).contains(&line))
}

fn is_test_source(path: &str) -> bool {
    path.starts_with("src/test/") || path.contains("/src/test/")
}
