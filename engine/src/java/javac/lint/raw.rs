//! `rawtypes`: a generic class named without type arguments, at the line of its name, as `found raw type: List`.
use crate::engine::source::{SourceFile, parent};
use super::Lint;
use super::shown::{class_shown, outer};
use crate::java::types::index::TypeIndex;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

pub fn check(lint: &Lint) {
    crate::engine::source::walk(lint.file.tree.root_node(), |node| {
        if !matches!(node.kind(), "type_identifier" | "scoped_type_identifier") || !whole_type(node) {
            return;
        }
        let Some(name) = raw_name(lint.index, lint.resolver, lint.file, node) else { return };
        let line = last_segment(node).start_position().row + 1;
        // javac reports the components of a record twice: once for the field and once for the accessor.
        let times = if is_record_component(node) { 2 } else { 1 };
        for _ in 0..times {
            lint.report(line, "rawtypes", format!("found raw type: {name}"));
        }
    });
}

/// Whether the node is a type in its own right: not the name inside `List<String>`, not a part of a
/// qualified name, not the name of a type parameter, and not a place javac does not check for raw types.
fn whole_type(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "generic_type" => holder.named_child(0) != Some(node),
        "scoped_type_identifier" | "type_parameter" | "cast_expression" | "class_literal" | "method_reference" | "annotation" | "marker_annotation" | "import_declaration" => false,
        // `x instanceof List` is not checked; the pattern `x instanceof List l` is.
        "instanceof_expression" => holder.child_by_field_name("right") != Some(node) || holder.child_by_field_name("name").is_some(),
        _ => true,
    }
}

/// The name javac prints for a raw type at `node`, when it is one: the simple name, with the classes around
/// it for a class that is not static. A class that is not static also counts as raw when it is written through
/// a generic outer class without type arguments, `Outer.Inner`.
fn raw_name(index: &TypeIndex, resolver: &Resolver, file: &SourceFile, node: Node) -> Option<String> {
    let class = resolver.class_name(node, file.text_of(node))?;
    index.get(&class)?;
    let through_raw_outer = node.kind() == "scoped_type_identifier"
        && node.child(0).is_some_and(|first| first.kind() != "generic_type")
        && outer(index, &class).is_some_and(|around| index.generic(around));
    if !index.generic(&class) && !through_raw_outer {
        return None;
    }
    Some(class_shown(index, &class))
}

fn last_segment(node: Node) -> Node {
    if node.kind() == "scoped_type_identifier" { crate::engine::source::named_children(node).last().copied().unwrap_or(node) } else { node }
}

/// A component of a record: `record R(List items)`.
pub fn is_record_component(node: Node) -> bool {
    parent(node).and_then(parent).and_then(parent).is_some_and(|header| header.kind() == "record_declaration")
        && parent(node).is_some_and(|holder| holder.kind() == "formal_parameter")
}
