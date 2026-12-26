use crate::engine::source::{SourceFile, walk};
use tree_sitter::Node;

/// Whether a value has to be read where it is declared: it reads a clock, or reads an object that a statement before
/// its first use calls or passes on. Mirrors the VariableDeclarationUsageDistance suppressions Checkstyle runs with.
pub fn taken_before(file: &SourceFile, value: Node, between: &[Node]) -> bool {
    let mut clock = false;
    let mut read = Vec::new();
    walk(value, |node| {
        if node.kind() != "method_invocation" || deferred(node, value) {
            return;
        }
        clock |= reads_clock(file, node);
        read.extend(objects(file, node));
    });
    clock || between.iter().any(|statement| touches(file, *statement, &read))
}

/// Whether a call sits in a lambda or a class body inside the value, so it does not run at the declaration.
fn deferred(call: Node, value: Node) -> bool {
    std::iter::successors(Some(call), |node| node.parent().filter(|_| *node != value))
        .any(|node| matches!(node.kind(), "lambda_expression" | "class_body"))
}

fn reads_clock(file: &SourceFile, call: Node) -> bool {
    let text = |field| call.child_by_field_name(field).map(|part| file.text_of(part));
    matches!(
        (text("object"), text("name")),
        (Some("System"), Some("nanoTime" | "currentTimeMillis")) | (Some("Instant"), Some("now"))
    )
}

fn touches(file: &SourceFile, statement: Node, read: &[&str]) -> bool {
    let mut touched = false;
    walk(statement, |node| {
        if matches!(node.kind(), "method_invocation" | "object_creation_expression") {
            touched |= objects(file, node).iter().any(|object| read.contains(object));
        }
    });
    touched
}

/// The variables and `this` fields a call is made on or takes as arguments. A name in capitals is a type or constant.
fn objects<'f>(file: &'f SourceFile, call: Node) -> Vec<&'f str> {
    let receiver = call.child_by_field_name("object");
    let arguments = call.child_by_field_name("arguments");
    let mut cursor = call.walk();
    receiver
        .into_iter()
        .chain(
            arguments
                .into_iter()
                .flat_map(|list| list.named_children(&mut cursor).collect::<Vec<_>>()),
        )
        .filter_map(|node| variable(file, node))
        .collect()
}

fn variable<'f>(file: &'f SourceFile, node: Node) -> Option<&'f str> {
    let mut node = node;
    while node.kind() == "parenthesized_expression" {
        node = node.named_child(0)?;
    }
    let name = match node.kind() {
        "identifier" => node,
        "field_access" if node.child_by_field_name("object")?.kind() == "this" => node.child_by_field_name("field")?,
        _ => return None,
    };
    Some(file.text_of(name)).filter(|text| text.starts_with(|c: char| c.is_lowercase() || c == '_' || c == '$'))
}
