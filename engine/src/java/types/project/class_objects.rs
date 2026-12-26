//! Which `Class` objects the code names, and the outline of a file that keeps the places that do.
use crate::engine::source::{SourceFile, Up, walk};
use crate::java::types::expr::Receiver;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::Type;
use crate::java::types::scope::{FileScope, Resolver, enclosing_types};
use crate::java::types::super_wildcards::super_wildcard;
use rayon::prelude::*;
use std::collections::HashSet;
use tree_sitter::Node;

const CLASS_BODIES: [&str; 4] = ["class_body", "interface_body", "enum_body", "annotation_type_body"];

/// What a block that runs on its own belongs to.
const WITH_CODE: [&str; 5] = [
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "static_initializer",
    "class_body",
];

pub fn class_literals(files: &[SourceFile], scopes: &[FileScope], index: &TypeIndex) -> HashSet<String> {
    files
        .par_iter()
        .zip(scopes)
        .flat_map_iter(|(file, scope)| {
            let resolver = Resolver::new(index, file, scope);
            let mut found = Vec::new();
            walk(file.tree.root_node(), |node| match node.kind() {
                "class_literal" => {
                    let named = node.named_child(0).and_then(|written| resolver.type_node(written));
                    found.extend(named.and_then(|kind| match kind {
                        Type::Class(name, _) => Some(name),
                        _ => None,
                    }));
                }
                "assert_statement" => found.extend(enclosing_types(scope, node).pop()),
                "method_invocation" => found.extend(loaded_by_name(&resolver, index, node)),
                _ => {}
            });
            found
        })
        .collect()
}

fn loads_class(file: &SourceFile, node: Node) -> bool {
    let name = node.child_by_field_name("name").map(|name| file.text_of(name));
    node.kind() == "class_literal" || (name == Some("forName") && node.child_by_field_name("object").is_some())
}

/// The class `Class.forName` loads when its one argument is a constant: javac writes the name into the class file.
fn loaded_by_name(resolver: &Resolver, index: &TypeIndex, call: Node) -> Option<String> {
    let arguments = call.child_by_field_name("arguments")?;
    if resolver.file.text_of(call.child_by_field_name("name")?) != "forName" || arguments.named_child_count() != 1 {
        return None;
    }
    let on_class = matches!(
        resolver.receiver(call.child_by_field_name("object")?)?,
        Receiver::Static(owner) if owner == "java.lang.Class"
    );
    let binary = resolver
        .constant_string(arguments.named_child(0)?)
        .filter(|_| on_class)?;
    let dotted = binary.replace('$', ".");
    Some(if index.get(&dotted).is_some() { dotted } else { binary })
}

/// The file with the bodies of methods, constructors and initializers blanked, unless a class is declared inside, a
/// `? super` wildcard is written inside, or a unicode escape is (it can spell `super`).
/// Every byte keeps its place, so what is left sits at the same line and column.
pub fn outline(file: &SourceFile) -> String {
    let mut bytes = file.text.as_bytes().to_vec();
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        if !is_code_body(node) {
            let mut cursor = node.walk();
            pending.extend(node.children(&mut cursor));
        } else if !tells_types(file, node) {
            blank(&mut bytes[node.start_byte() + 1..node.end_byte() - 1]);
            keep_class_objects(file, node, &mut bytes);
        }
    }
    String::from_utf8(bytes).expect("blanking keeps the text valid")
}

fn is_code_body(node: Node) -> bool {
    matches!(node.kind(), "block" | "constructor_body")
        && node.up().is_some_and(|parent| WITH_CODE.contains(&parent.kind()))
        && node.end_byte() - node.start_byte() >= 2
}

/// Whether a body holds something the type index reads.
fn tells_types(file: &SourceFile, body: Node) -> bool {
    let mut found = file.text[body.start_byte()..body.end_byte()].contains("\\u");
    walk(body, |inner| {
        found |= CLASS_BODIES.contains(&inner.kind()) || super_wildcard(inner);
    });
    found
}

/// Writes spaces over everything but the line ends.
fn blank(bytes: &mut [u8]) {
    let written = bytes.iter_mut().filter(|byte| !matches!(byte, b'\n' | b'\r'));
    written.for_each(|byte| *byte = b' ');
}

/// Puts back, as statements of the blanked body, the class literals, `forName` calls and `assert` statements that
/// `class_literals` reads.
fn keep_class_objects(file: &SourceFile, body: Node, bytes: &mut [u8]) {
    let mut kept: Vec<(usize, usize, bool)> = Vec::new();
    walk(body, |node| {
        let inside = kept.last().is_some_and(|(_, end, _)| node.start_byte() < *end);
        match node.kind() {
            "assert_statement" if !inside => kept.push((node.start_byte(), node.end_byte(), false)),
            "class_literal" | "method_invocation" if !inside && loads_class(file, node) => {
                kept.push((node.start_byte(), node.end_byte(), true));
            }
            _ => {}
        }
    });
    for (start, end, _) in &kept {
        bytes[*start..*end].copy_from_slice(&file.text.as_bytes()[*start..*end]);
    }
    for (start, end, _) in kept.into_iter().filter(|(_, _, literal)| *literal) {
        let after = bytes[end..body.end_byte()]
            .iter()
            .position(|byte| !matches!(byte, b'\n' | b'\r'))
            .map(|at| end + at);
        match after.filter(|at| bytes[*at] == b' ') {
            Some(at) => bytes[at] = b';',
            None => blank(&mut bytes[start..end]),
        }
    }
}
