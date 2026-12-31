//! Whether a file can have unchecked warnings beyond the casts and varargs the engine reports itself. Those need a
//! value of a raw type, a raw type written in the file, a class inheriting from a raw type, a method whose
//! signature holds a raw type, or an override of a generic method by one that is not. The gate looks at every place
//! of the file that can bring one in and hands the file back to javac at the first it finds, or at the first whose
//! type the engine does not know.
mod generic_overrides;

use super::super::cast::captured;
use super::Unchecked;
use super::casts::inferred_result;
use super::varargs::in_scope;
use crate::engine::source::{SourceFile, named_children, parent};
use crate::java::types::expr::unwrap;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::Type;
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
/// overrides another. Written types the engine does not know count too, and a `var` whose type javac infers in a way
/// the engine does not follow.
fn written_raw<'t>(unchecked: &Unchecked, root: Node<'t>) -> Option<(Node<'t>, &'static str)> {
    let lint = unchecked.lint;
    for node in nodes(root) {
        if !matches!(node.kind(), "type_identifier" | "scoped_type_identifier") || !counted(node) {
            continue;
        }
        let (text, annotated) = written_name(lint.file, node);
        if text == "var" {
            if inferred_local(unchecked, node) {
                return Some((node, "a `var` whose type javac infers"));
            }
            continue;
        }
        let class = unchecked
            .resolver
            .class_name(node, &text)
            .filter(|class| lint.index.get(class).is_some());
        if class.is_none() && !(node.kind() == "type_identifier" && in_scope(unchecked, node).contains(&text)) {
            return Some((node, "a type the engine does not know"));
        }
        if annotated {
            if class.is_some_and(|class| may_be_generic(lint.index, &class)) {
                return Some((node, "a raw type written with annotations"));
            }
            continue;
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

/// The name of a written type without the annotations between its parts, and whether it has any: `Outer.@N Inner`.
fn written_name(file: &SourceFile, node: Node) -> (String, bool) {
    let mut marks: Vec<Node> = Vec::new();
    let mut waiting = vec![node];
    while let Some(part) = waiting.pop() {
        if matches!(part.kind(), "marker_annotation" | "annotation") {
            marks.push(part);
        } else {
            waiting.extend(named_children(part));
        }
    }
    marks.sort_by_key(Node::start_byte);
    let mut text = String::new();
    let mut from = node.start_byte();
    for mark in &marks {
        text.push_str(&file.text[from..mark.start_byte()]);
        from = mark.end_byte();
    }
    text.push_str(&file.text[from..node.end_byte()]);
    (text.split_whitespace().collect(), !marks.is_empty())
}

/// Whether a class, or a class around it, takes type arguments, so that its bare name can be a raw type.
fn may_be_generic(index: &TypeIndex, class: &str) -> bool {
    let mut ends = class.match_indices('.').map(|(end, _)| end).chain([class.len()]);
    ends.any(|end| index.get(&class[..end]).is_some() && index.generic(&class[..end]))
}

/// Whether the locals declared with this `var` have a type the engine can get wrong: one javac infers and the engine
/// does not solve, or the variable it captures a wildcard to, which it widens to the bound. The parameter of a lambda
/// is as one without `var`.
fn inferred_local(unchecked: &Unchecked, written: Node) -> bool {
    let Some(declaration) = parent(written) else {
        return true;
    };
    let value_of = |holder: Node<'_>| {
        holder.child_by_field_name("value").map(unwrap).map(|value| {
            let inferred = inferred_value(unchecked, value) && !unchecked.resolver.solved(value);
            (inferred, unchecked.resolver.type_of(value))
        })
    };
    match declaration.kind() {
        "formal_parameter" => false,
        "enhanced_for_statement" => {
            value_of(declaration).is_none_or(|(inferred, kind)| inferred || kind.is_none_or(|kind| kind.has_wildcard()))
        }
        "resource" => {
            value_of(declaration).is_none_or(|(inferred, kind)| inferred || kind.is_none_or(|kind| captured(&kind)))
        }
        "local_variable_declaration" => declaration
            .children_by_field_name("declarator", &mut declaration.walk())
            .any(|declarator| {
                value_of(declarator).is_none_or(|(inferred, kind)| inferred || kind.is_none_or(|kind| captured(&kind)))
            }),
        _ => true,
    }
}

/// Whether javac infers the type of a `var` initializer. A call with written type arguments infers nothing, and
/// another `var` is judged where it is declared.
fn inferred_value(unchecked: &Unchecked, value: Node) -> bool {
    let written = value.kind() == "method_invocation" && value.child_by_field_name("type_arguments").is_some();
    if written || value.kind() == "identifier" {
        return false;
    }
    inferred_result(unchecked, value)
        || (value.kind() == "object_creation_expression"
            && crate::java::javac::classes::diamond(unchecked.lint.file, value))
}

/// Why a raw type written at a node needs javac, if it does.
fn raw_place(unchecked: &Unchecked, node: Node) -> Option<&'static str> {
    let mut current = parent(node);
    while let Some(at) = current {
        match at.kind() {
            "type_parameters" => return Some("a type parameter bounded by a raw type"),
            "type_arguments"
                if parent(at).is_some_and(|holder| {
                    matches!(holder.kind(), "method_invocation" | "explicit_constructor_invocation")
                }) =>
            {
                return Some("a raw type given as a type argument of a call");
            }
            "method_declaration" => {
                let result = at.child_by_field_name("type");
                let in_result = result
                    .is_some_and(|kind| kind.start_byte() <= node.start_byte() && node.end_byte() <= kind.end_byte());
                return (in_result && overrides(unchecked, at))
                    .then_some("a raw result type of a method that overrides another");
            }
            "class_body"
            | "block"
            | "formal_parameters"
            | "field_declaration"
            | "local_variable_declaration"
            | "superclass"
            | "super_interfaces"
            | "extends_interfaces" => return None,
            _ => current = parent(at),
        }
    }
    None
}

fn overrides(unchecked: &Unchecked, method: Node) -> bool {
    let lint = unchecked.lint;
    let Some(owner) = crate::java::types::scope::enclosing_types(lint.scope, method)
        .into_iter()
        .next()
    else {
        return true;
    };
    let Some(name) = method.child_by_field_name("name").map(|name| lint.file.text_of(name)) else {
        return true;
    };
    let arity = parameter_count(method);
    lint.index
        .methods(&owner, name)
        .into_iter()
        .any(|(info, found)| info.name != owner && found.parameters.len() == arity)
}

fn parameter_count(method: Node) -> usize {
    method.child_by_field_name("parameters").map_or(0, |list| {
        named_children(list)
            .iter()
            .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
            .count()
    })
}

/// A whole written type: not the name inside `List<String>`, a part of a qualified name, a type parameter's own name,
/// or the type of an `instanceof` test without a pattern, which brings in no value.
fn counted(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "generic_type" => holder.named_child(0) != Some(node),
        "scoped_type_identifier"
        | "type_parameter"
        | "import_declaration"
        | "module_import_declaration"
        | "package_declaration" => false,
        "instanceof_expression" => {
            holder.child_by_field_name("right") != Some(node) || holder.child_by_field_name("name").is_some()
        }
        _ => true,
    }
}

fn declared_classes<'t>(unchecked: &Unchecked, root: Node<'t>) -> Option<(Node<'t>, &'static str)> {
    unchecked
        .lint
        .scope
        .names
        .values()
        .any(|class| unchecked.inherits_raw(class))
        .then_some((
            root,
            "a class that inherits from a raw type, or from a type the engine does not know",
        ))
}

/// A method with no type parameters of its own that overrides one with type parameters: javac checks its result
/// with an unchecked conversion.
fn generic_overrides<'t>(unchecked: &Unchecked, root: Node<'t>) -> Option<(Node<'t>, &'static str)> {
    let lint = unchecked.lint;
    for node in nodes(root) {
        if node.kind() != "method_declaration" || node.child_by_field_name("type_parameters").is_some() {
            continue;
        }
        let Some(owner) = crate::java::types::scope::enclosing_types(lint.scope, node)
            .into_iter()
            .next()
        else {
            return Some((node, "a method of a class the engine does not name"));
        };
        let name = lint.file.text_of(node.child_by_field_name("name")?);
        let arity = parameter_count(node);
        if generic_overrides::declares(lint, &owner, name, arity) {
            return Some((node, "a method that overrides a generic method"));
        }
    }
    None
}

/// A type variable with one bound has the members of that bound. A name that two type variables around the use share
/// stays a variable.
pub(super) fn bounded(unchecked: &Unchecked, at: Node, owner: Type) -> Type {
    let Type::Variable(name) = &owner else {
        return owner;
    };
    let bounds = unchecked.resolver.upper_bounds(at, name);
    match bounds.as_deref().filter(|_| unchecked.resolver.unambiguous(at, &owner)) {
        Some([only]) => only.clone(),
        _ => owner,
    }
}

fn values<'t>(unchecked: &Unchecked, root: Node<'t>) -> Option<(Node<'t>, &'static str)> {
    nodes(root)
        .into_iter()
        .find_map(|node| super::values::value(unchecked, node).map(|why| (node, why)))
}
