//! A class that asks whether a collaborator is there may well be without it: the ambient one is then its default,
//! not a bypass.
use crate::engine::source::{SourceFile, children, parent, walk};
use std::collections::HashSet;
use tree_sitter::Node;

const PRESENCE_CALLS: &[&str] = &[
    "ofNullable",
    "isNull",
    "nonNull",
    "requireNonNullElse",
    "requireNonNullElseGet",
];

fn in_constructor(node: Node) -> bool {
    let mut current = parent(node);
    while let Some(at) = current {
        if matches!(at.kind(), "constructor_declaration" | "compact_constructor_declaration") {
            return true;
        }
        current = parent(at);
    }
    false
}

fn last<'f>(file: &'f SourceFile, node: Node) -> &'f str {
    file.text_of(node).rsplit('.').next().unwrap_or_default()
}

/// The names that the class's methods compare with `null` or wrap as optional, and the fields behind local copies.
pub fn tested<'f>(file: &'f SourceFile, body: Node) -> HashSet<&'f str> {
    let mut found = HashSet::new();
    let mut copies = Vec::new();
    walk(body, |node| {
        if node.kind() == "variable_declarator"
            && let (Some(name), Some(value)) = (node.child_by_field_name("name"), node.child_by_field_name("value"))
            && matches!(value.kind(), "identifier" | "field_access")
        {
            copies.push((file.text_of(name), last(file, value)));
        }
        let tested: Vec<Node> = match node.kind() {
            "binary_expression" => {
                let sides: Vec<Node> = ["left", "right"]
                    .iter()
                    .filter_map(|side| node.child_by_field_name(side))
                    .collect();
                if !sides.iter().any(|side| side.kind() == "null_literal") {
                    return;
                }
                sides
            }
            "method_invocation"
                if node
                    .child_by_field_name("name")
                    .is_some_and(|name| PRESENCE_CALLS.contains(&file.text_of(name))) =>
            {
                node.child_by_field_name("arguments")
                    .and_then(|list| children(list).into_iter().find(|part| part.is_named()))
                    .into_iter()
                    .collect()
            }
            _ => return,
        };
        if !in_constructor(node) {
            found.extend(tested.into_iter().map(|part| last(file, part)));
        }
    });
    for (copy, field) in copies {
        if found.contains(copy) {
            found.insert(field);
        }
    }
    found
}
