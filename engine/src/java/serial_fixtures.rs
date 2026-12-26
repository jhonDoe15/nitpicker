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
    let mut seen = Seen::default();
    walk(file.tree.root_node(), |node| seen.read(file, node));
    let mut used = HashSet::new();
    for args in &seen.arguments {
        walk(*args, |node| {
            let qualifier = node
                .parent()
                .is_some_and(|parent| matches!(parent.kind(), "method_invocation" | "field_access"));
            if matches!(node.kind(), "identifier" | "type_identifier") && !qualifier {
                used.insert(file.text_of(node));
            }
        });
    }
    let through_variable = |name: &str| {
        let mut variables = seen.variables.iter();
        variables.any(|(variable, kind)| *kind == name && used.contains(variable))
    };
    let range = |(name, node): &(&str, Node)| {
        let fixture = used.contains(name) || through_variable(name);
        (file.line(*node), node.end_position().row + 1, fixture)
    };
    seen.types.iter().map(range).collect()
}

#[derive(Default)]
struct Seen<'t> {
    types: Vec<(&'t str, Node<'t>)>,
    /// The name and the written type of every variable.
    variables: Vec<(&'t str, &'t str)>,
    /// The argument lists of the calls that serialize.
    arguments: Vec<Node<'t>>,
}

impl<'t> Seen<'t> {
    fn read(&mut self, file: &'t SourceFile, node: Node<'t>) {
        let text = |field: &'static str| node.field(field).map(|part| file.text_of(part));
        match node.kind() {
            "class_declaration" | "record_declaration" => {
                self.types.extend(text("name").map(|name| (name, node)));
            }
            "local_variable_declaration" | "field_declaration" => {
                let names = declarators(node).into_iter().filter_map(|one| one.field("name"));
                let kind = text("type");
                self.variables
                    .extend(names.filter_map(|name| Some((file.text_of(name), kind?))));
            }
            "formal_parameter" => self.variables.extend(text("name").zip(text("type"))),
            "method_invocation" if text("name").is_some_and(|name| SERIALIZER_CALLS.contains(&name)) => {
                self.arguments.extend(node.field("arguments"));
            }
            _ => {}
        }
    }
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
