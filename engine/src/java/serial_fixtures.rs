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

/// The 1-based inclusive line range of every type declared in a test source, with whether a serializer call takes or
/// returns that type. A file outside a test source has none.
pub fn type_ranges(file: &SourceFile) -> Vec<(usize, usize, bool)> {
    if !in_test_source_set(&file.path) {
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
            let qualifier = node
                .parent()
                .is_some_and(|parent| matches!(parent.kind(), "method_invocation" | "field_access"));
            if matches!(node.kind(), "identifier" | "type_identifier") && !qualifier {
                used.insert(file.text_of(node).to_string());
            }
        });
    }
    types
        .into_iter()
        .map(|(name, node)| {
            let fixture = used.contains(&name)
                || variables
                    .iter()
                    .any(|(variable, kind)| kind == &name && used.contains(variable));
            (file.line(node), node.end_position().row + 1, fixture)
        })
        .collect()
}

/// Whether the innermost type around a line is a fixture, so a production type nested in a fixture still reports.
pub fn covered(ranges: &[(usize, usize, bool)], line: usize) -> bool {
    ranges
        .iter()
        .filter(|(first, last, _)| (*first..=*last).contains(&line))
        .min_by_key(|(first, last, _)| last - first)
        .is_some_and(|(_, _, fixture)| *fixture)
}

pub(crate) fn is_test_source(path: &str) -> bool {
    path.starts_with("src/test/") || path.contains("/src/test/")
}

/// Whether a file sits in a test source set: a set other than `main` under `src/` whose name, split at capitals, `-`
/// and `_`, has the word `it` or a word that starts with `test`.
pub(crate) fn in_test_source_set(path: &str) -> bool {
    let folders: Vec<&str> = path.split('/').collect();
    folders.windows(2).any(|pair| {
        pair[0] == "src"
            && pair[1] != "main"
            && words(pair[1])
                .iter()
                .any(|word| word == "it" || word.starts_with("test"))
    })
}

fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    for c in name.chars() {
        if c.is_uppercase() || matches!(c, '-' | '_') {
            words.push(String::new());
        }
        if c.is_alphanumeric() {
            words.last_mut().expect("a word").extend(c.to_lowercase());
        }
    }
    words
}
