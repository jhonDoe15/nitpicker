//! Whether a file can have unchecked warnings beyond the casts and varargs the engine reports itself. Those need a
//! value of a raw type, a raw type written in the file, a class inheriting from a raw type, a method whose
//! signature holds a raw type, or an override of a generic method by one that is not. The gate looks at every place
//! of the file that can bring one in and hands the file back to javac at the first it finds, or at the first whose
//! type the engine does not know.
use super::Unchecked;
use super::varargs::in_scope;
use crate::engine::source::{named_children, parent};
use tree_sitter::Node;

pub fn check(unchecked: &Unchecked) {
    if unchecked.handed() {
        return;
    }
    let root = unchecked.lint.file.tree.root_node();
    let found = written_raw(unchecked, root)
        .or_else(|| declared_classes(unchecked, root))
        .or_else(|| generic_overrides(unchecked, root))
        .or_else(|| values(unchecked, root));
    if let Some((node, why)) = found {
        unchecked.hand_back(node, why);
    }
}

/// The nodes of a file in order, without annotations, which hold only constants.
pub fn nodes(root: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "marker_annotation" | "annotation") {
            continue;
        }
        found.push(node);
        let mut kids = named_children(node);
        kids.reverse();
        stack.extend(kids);
    }
    found
}

/// Raw types written where no value carries them on: in the bounds of a type parameter (a variable bounded by a raw
/// type makes calls on it unchecked), as explicit type arguments of a call, or as the result of a method that
/// overrides another. Written types the engine does not know count too.
fn written_raw<'t>(unchecked: &Unchecked, root: Node<'t>) -> Option<(Node<'t>, &'static str)> {
    let lint = unchecked.lint;
    for node in nodes(root) {
        if !matches!(node.kind(), "type_identifier" | "scoped_type_identifier") || !counted(node) {
            continue;
        }
        let text: String = lint.file.text_of(node).split_whitespace().collect();
        let class = unchecked.resolver.class_name(node, &text).filter(|class| lint.index.get(class).is_some());
        if class.is_none() && !(node.kind() == "type_identifier" && in_scope(unchecked, node).contains(&text)) {
            return Some((node, "a type the engine does not know"));
        }
        if super::super::raw::raw_name(lint.index, unchecked.resolver, lint.file, node).is_none() {
            continue;
        }
        if let Some(why) = raw_place(unchecked, node) {
            return Some((node, why));
        }
    }
    None
}

/// Why a raw type written at a node needs javac, if it does.
fn raw_place(unchecked: &Unchecked, node: Node) -> Option<&'static str> {
    let mut current = parent(node);
    while let Some(at) = current {
        match at.kind() {
            "type_parameters" => return Some("a type parameter bounded by a raw type"),
            "type_arguments" if parent(at).is_some_and(|holder| matches!(holder.kind(), "method_invocation" | "explicit_constructor_invocation")) => {
                return Some("a raw type given as a type argument of a call");
            }
            "method_declaration" => {
                let result = at.child_by_field_name("type");
                let in_result = result.is_some_and(|kind| kind.start_byte() <= node.start_byte() && node.end_byte() <= kind.end_byte());
                return (in_result && overrides(unchecked, at)).then_some("a raw result type of a method that overrides another");
            }
            "class_body" | "block" | "formal_parameters" | "field_declaration" | "local_variable_declaration" | "superclass" | "super_interfaces" | "extends_interfaces" => return None,
            _ => current = parent(at),
        }
    }
    None
}

fn overrides(unchecked: &Unchecked, method: Node) -> bool {
    let lint = unchecked.lint;
    let Some(owner) = crate::java::types::scope::enclosing_types(lint.scope, method).into_iter().next() else { return true };
    let Some(name) = method.child_by_field_name("name").map(|name| lint.file.text_of(name)) else { return true };
    let arity = parameter_count(method);
    lint.index.methods(&owner, name).into_iter().any(|(info, found)| info.name != owner && found.parameters.len() == arity)
}

fn parameter_count(method: Node) -> usize {
    method.child_by_field_name("parameters").map_or(0, |list| named_children(list).iter().filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter")).count())
}

/// A whole written type: not the name inside `List<String>`, a part of a qualified name, a type parameter's own name,
/// or the type of an `instanceof` test without a pattern, which brings in no value.
fn counted(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "generic_type" => holder.named_child(0) != Some(node),
        "scoped_type_identifier" | "type_parameter" | "import_declaration" | "package_declaration" => false,
        "instanceof_expression" => holder.child_by_field_name("right") != Some(node) || holder.child_by_field_name("name").is_some(),
        _ => true,
    }
}

fn declared_classes<'t>(unchecked: &Unchecked, root: Node<'t>) -> Option<(Node<'t>, &'static str)> {
    unchecked.lint.scope.names.values().any(|class| unchecked.inherits_raw(class)).then_some((root, "a class that inherits from a raw type, or from a type the engine does not know"))
}

/// A method with no type parameters of its own that overrides one with type parameters: javac checks its result
/// with an unchecked conversion.
fn generic_overrides<'t>(unchecked: &Unchecked, root: Node<'t>) -> Option<(Node<'t>, &'static str)> {
    let lint = unchecked.lint;
    for node in nodes(root) {
        if node.kind() != "method_declaration" || node.child_by_field_name("type_parameters").is_some() {
            continue;
        }
        let Some(owner) = crate::java::types::scope::enclosing_types(lint.scope, node).into_iter().next() else { return Some((node, "a method of a class the engine does not name")) };
        let name = lint.file.text_of(node.child_by_field_name("name")?);
        let arity = parameter_count(node);
        let generic = lint.index.methods(&owner, name).into_iter().any(|(info, method)| info.name != owner && method.parameters.len() == arity && !method.type_parameters.is_empty());
        if generic {
            return Some((node, "a method that overrides a generic method"));
        }
    }
    None
}

fn values<'t>(unchecked: &Unchecked, root: Node<'t>) -> Option<(Node<'t>, &'static str)> {
    nodes(root).into_iter().find_map(|node| super::values::value(unchecked, node).map(|why| (node, why)))
}
