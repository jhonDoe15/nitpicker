//! What the fields of the sources are declared as.
use crate::engine::source::{SourceFile, children, walk};
use crate::java::helpers::{has_modifier, modifiers};
use crate::java::types::index::TypeIndex;
use crate::java::types::scope::{FileScope, enclosing_types};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

type FieldTest = fn(&SourceFile, Node, Node) -> bool;

fn mock_annotated(file: &SourceFile, field: Node) -> bool {
    let Some(holder) = modifiers(field) else {
        return false;
    };
    children(holder)
        .into_iter()
        .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"))
        .any(|annotation| {
            annotation
                .child_by_field_name("name")
                .is_some_and(|name| matches!(file.text_of(name), "Mock" | "org.mockito.Mock"))
        })
}

/// Fields whose uses StaticMockMember and MutableGuiceModule ask about: static `@Mock` fields, and the instance fields
/// that are not final in subclasses of Guice's `AbstractModule`.
pub fn fix_targets(files: &[SourceFile], scopes: &[FileScope], index: &TypeIndex) -> HashSet<(String, String)> {
    let mut targets = fields_where(files, scopes, |file, field, _| {
        has_modifier(field, "static") && mock_annotated(file, field)
    });
    let modules = fields_where(files, scopes, |_, field, _| {
        field.kind() == "field_declaration" && !has_modifier(field, "static") && !has_modifier(field, "final")
    });
    targets.extend(
        modules
            .into_iter()
            .filter(|(class, _)| index.is_subtype(class, "com.google.inject.AbstractModule")),
    );
    targets
}

pub fn fields_where(files: &[SourceFile], scopes: &[FileScope], test: FieldTest) -> HashSet<(String, String)> {
    files
        .par_iter()
        .zip(scopes)
        .flat_map_iter(|(file, scope)| {
            let mut found = Vec::new();
            walk(file.tree.root_node(), |node| {
                if !matches!(node.kind(), "field_declaration" | "constant_declaration") {
                    return;
                }
                let Some(class) = enclosing_types(scope, node).into_iter().next() else {
                    return;
                };
                let mut cursor = node.walk();
                for declarator in node
                    .children_by_field_name("declarator", &mut cursor)
                    .filter(|declarator| test(file, node, *declarator))
                {
                    found.extend(
                        declarator
                            .child_by_field_name("name")
                            .map(|name| (class.clone(), file.text_of(name).to_string())),
                    );
                }
            });
            found
        })
        .collect()
}

/// The value of an integer or character literal, with an optional minus sign.
pub fn integer_value(file: &SourceFile, node: Node) -> Option<i64> {
    let text = file.text_of(node).replace('_', "");
    match node.kind() {
        "parenthesized_expression" => integer_value(file, node.named_child(0)?),
        "unary_expression" if text.starts_with('-') => {
            integer_value(file, node.child_by_field_name("operand")?).map(|value| -value)
        }
        "decimal_integer_literal" => text.trim_end_matches(['l', 'L']).parse().ok(),
        "hex_integer_literal" => i64::from_str_radix(text.trim_end_matches(['l', 'L']).get(2..)?, 16).ok(),
        "character_literal" => {
            let inner = text.get(1..text.len() - 1)?;
            let mut chars = inner.chars();
            match (chars.next()?, chars.next()) {
                ('\\', Some(escaped)) if inner.len() == 2 => {
                    "btnfr\"'\\".find(escaped).map(|at| [8, 9, 10, 12, 13, 34, 39, 92][at])
                }
                (single, None) => Some(i64::from(u32::from(single))),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn integer_constants(files: &[SourceFile]) -> HashMap<String, Option<i64>> {
    let found: Vec<(String, i64)> = files
        .par_iter()
        .flat_map_iter(|file| {
            let mut found = Vec::new();
            walk(file.tree.root_node(), |node| {
                let constant = node.kind() == "constant_declaration"
                    || (node.kind() == "field_declaration"
                        && ["static", "final"].iter().all(|word| has_modifier(node, word)));
                if !constant {
                    return;
                }
                let mut cursor = node.walk();
                for declarator in node.children_by_field_name("declarator", &mut cursor) {
                    let value = declarator
                        .child_by_field_name("value")
                        .and_then(|value| integer_value(file, value));
                    if let (Some(name), Some(value)) = (declarator.child_by_field_name("name"), value) {
                        found.push((file.text_of(name).to_string(), value));
                    }
                }
            });
            found
        })
        .collect();
    let mut numbers: HashMap<String, Option<i64>> = HashMap::new();
    for (name, value) in found {
        let entry = numbers.entry(name).or_insert(Some(value));
        if *entry != Some(value) {
            *entry = None;
        }
    }
    numbers
}
