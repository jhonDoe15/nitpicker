//! `rawtypes`: a generic class named without type arguments, at the line of its name, as `found raw type: List`.
pub mod references;

use super::Lint;
use super::shown::{class_shown, outer};
use crate::engine::source::{SourceFile, parent};
use crate::java::types::index::TypeIndex;
use crate::java::types::model::Type;
use crate::java::types::scope::{Resolver, type_parameter};
use tree_sitter::Node;

pub fn check(lint: &Lint) {
    let checks_loops = crate::java::types::project::jdk_major() >= LOOP_VARIABLES_CHECKED_FROM;
    let linting = std::cell::OnceCell::new();
    crate::engine::source::walk(lint.file.tree.root_node(), |node| {
        if checks_loops && node.kind() == "enhanced_for_statement" {
            loop_variable(lint, linting.get_or_init(|| lint.resolver.linting()), node);
        }
        if node.kind() == "method_reference" && raw_qualifier(lint, node) {
            lint.hand_back(
                &[RAWTYPES],
                node,
                "javac reports a raw method reference qualifier only when inference keeps it raw",
            );
        }
        if !matches!(node.kind(), "type_identifier" | "scoped_type_identifier") || reference_qualifier(node) {
            return;
        }
        if !whole_type(node) || argument_of_class(lint, node) {
            return;
        }
        if node.kind() == "scoped_type_identifier" && node.child(0).is_some_and(|first| first.kind() == "generic_type")
        {
            if parent(node).is_none_or(|holder| holder.kind() != "generic_type") && generic_member(lint, node) {
                lint.hand_back(
                    &[RAWTYPES],
                    node,
                    "a member type of a parameterized type, which javac checks on its own",
                );
            }
            return;
        }
        let Some(name) = raw_name(lint.index, lint.resolver, lint.file, node) else {
            return;
        };
        let line = last_segment(node).start_position().row + 1;
        // javac reports the components of a record twice: once for the field and once for the accessor.
        let times = if is_record_component(node) { 2 } else { 1 };
        for _ in 0..times {
            lint.report(line, RAWTYPES, format!("found raw type: {name}"));
        }
    });
}

/// The first javac that checks the type it infers for the `var` of a `for` over elements.
const LOOP_VARIABLES_CHECKED_FROM: u32 = 25;

/// `for (var row : rows)` over the elements of a `List<List>`.
fn loop_variable<'t>(lint: &Lint<'t>, resolver: &Resolver, node: Node<'t>) {
    let (Some(written), Some(value)) = (node.child_by_field_name("type"), node.child_by_field_name("value")) else {
        return;
    };
    if !resolver.inferred_local(lint.file.text_of(written)) {
        return;
    }
    let Some(iterated) = resolver.type_of(value) else {
        return lint.hand_back(&[RAWTYPES], node, "the type of the elements is not known");
    };
    if resolver.raw(&iterated) {
        return;
    }
    let below_raw = matches!(iterated, Type::Class(..)) && raw_ancestor(resolver, &iterated.name());
    let Some(element) = resolver.loop_element(iterated) else {
        return lint.hand_back(&[RAWTYPES], node, "the type of the elements is not known");
    };
    let mut found = Vec::new();
    raw_parts(resolver, &element, true, &mut found);
    if !found.is_empty() && (below_raw || super::cast::inferred(lint.resolver, value)) {
        return lint.hand_back(
            &[RAWTYPES],
            node,
            "the engine may read the type of the elements otherwise than javac",
        );
    }
    for class in found {
        lint.report(
            written.start_position().row + 1,
            RAWTYPES,
            format!("found raw type: {}", class_shown(lint.index, &class)),
        );
    }
}

/// Whether a class extends or implements a raw type, whose members javac erases.
fn raw_ancestor(resolver: &Resolver, class: &str) -> bool {
    resolver
        .index
        .lineage(class)
        .iter()
        .filter_map(|ancestor| resolver.index.get(ancestor))
        .any(|info| info.generic_supers.iter().any(|above| resolver.raw(above)))
}

fn array_element(kind: &Type) -> &Type {
    if let Type::Array(element) = kind {
        array_element(element)
    } else {
        kind
    }
}

/// The raw classes in a type, one for each place. The argument of a whole `Class<List>` is left out (`argument_of_class`).
fn raw_parts(resolver: &Resolver, kind: &Type, whole: bool, found: &mut Vec<String>) {
    match kind {
        Type::Class(class, _) if resolver.raw(kind) => found.push(class.clone()),
        Type::Class(class, given) => {
            let bare = |argument: &Type| resolver.raw(array_element(argument));
            given
                .iter()
                .filter(|argument| !(whole && class == "java.lang.Class" && bare(argument)))
                .for_each(|argument| raw_parts(resolver, argument, false, found));
        }
        Type::Array(element) => raw_parts(resolver, element, whole, found),
        Type::Bounded(_, bound) => raw_parts(resolver, bound, false, found),
        _ => {}
    }
}

pub const RAWTYPES: &str = "rawtypes";

/// Whether `Outer<String>.Inner` names a generic member type, or one the engine does not know.
fn generic_member(lint: &Lint, node: Node) -> bool {
    let mut depth = 0;
    let plain: String = lint
        .file
        .text_of(node)
        .chars()
        .filter(|letter| {
            depth += i32::from(*letter == '<') - i32::from(*letter == '>');
            depth == 0 && !matches!(letter, '>' | ' ' | '\n' | '\r' | '\t')
        })
        .collect();
    lint.resolver
        .class_name(node, &plain)
        .is_none_or(|class| lint.index.get(&class).is_none() || lint.index.generic(&class))
}

/// The type a method reference is written on: `List::isEmpty`.
fn reference_qualifier(node: Node) -> bool {
    parent(node).is_some_and(|holder| holder.kind() == "method_reference" && holder.named_child(0) == Some(node))
}

/// A method reference written on a generic class without type arguments, `List::isEmpty`, whose qualifier the code
/// may also spell as a plain name.
fn raw_qualifier(lint: &Lint, reference: Node) -> bool {
    let Some(qualifier) = reference.named_child(0) else {
        return false;
    };
    if !matches!(
        qualifier.kind(),
        "identifier" | "type_identifier" | "scoped_identifier" | "scoped_type_identifier" | "field_access"
    ) {
        return false;
    }
    let text: String = lint.file.text_of(qualifier).split_whitespace().collect();
    let first = text.split('.').next().unwrap_or_default();
    if lint.resolver.binding(qualifier, first).is_some() {
        return false;
    }
    lint.resolver
        .class_name(qualifier, &text)
        .is_some_and(|class| lint.index.generic(&class) && references::kept_raw(lint.resolver, reference, &class))
}

/// A type argument of `java.lang.Class` written as a whole type, `Class<List> c` or `Class<List>[]`, which javac leaves
/// out of the raw type check, as are `Class<List[]>` and a method's explicit `<Class<List>>`; inside another type's
/// arguments, `Map<String, Class<List>>`, it is checked.
fn argument_of_class(lint: &Lint, node: Node) -> bool {
    let mut argument = node;
    while let Some(array) = parent(argument).filter(|holder| matches!(holder.kind(), "array_type" | "annotated_type")) {
        argument = array;
    }
    let Some(generic) = parent(argument)
        .filter(|list| list.kind() == "type_arguments")
        .and_then(parent)
        .filter(|holder| holder.kind() == "generic_type")
    else {
        return false;
    };
    let mut whole = generic;
    while let Some(array) = parent(whole).filter(|holder| holder.kind() == "array_type") {
        whole = array;
    }
    let of_call = |list: Node| {
        parent(list).is_some_and(|call| matches!(call.kind(), "method_invocation" | "explicit_constructor_invocation"))
    };
    if parent(whole)
        .is_some_and(|outer| outer.kind() == "wildcard" || (outer.kind() == "type_arguments" && !of_call(outer)))
    {
        return false;
    }
    let Some(head) = generic.named_child(0) else {
        return false;
    };
    lint.resolver
        .class_name(head, lint.file.text_of(head))
        .is_some_and(|class| class == "java.lang.Class")
}

/// Whether the node is a type in its own right: not the name inside `List<String>`, not a part of a
/// qualified name, not the name of a type parameter, and not a place javac does not check for raw types: a cast's
/// type, a `permits` clause and the element of an array class literal, arrays included.
fn whole_type(node: Node) -> bool {
    let mut holder = parent(node);
    while let Some(array) = holder.filter(|holder| holder.kind() == "array_type") {
        let unchecked_place = |outer: Node| match outer.kind() {
            "cast_expression" | "class_literal" | "method_reference" => true,
            "instanceof_expression" => {
                outer.child_by_field_name("name").is_none() && outer.child_by_field_name("pattern").is_none()
            }
            _ => false,
        };
        if parent(array).is_some_and(unchecked_place) {
            return false;
        }
        holder = parent(array);
    }
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "generic_type" => holder.named_child(0) != Some(node),
        "type_list" => parent(holder).is_none_or(|clause| clause.kind() != "permits"),
        "scoped_type_identifier"
        | "type_parameter"
        | "cast_expression"
        | "class_literal"
        | "method_reference"
        | "annotation"
        | "marker_annotation"
        | "import_declaration"
        | "module_import_declaration" => false,
        // `x instanceof List` is not checked; the pattern `x instanceof List l` is.
        "instanceof_expression" => {
            holder.child_by_field_name("right") != Some(node) || holder.child_by_field_name("name").is_some()
        }
        _ => true,
    }
}

/// The name javac prints for a raw type at `node`, when it is one: the simple name, with the classes around
/// it for a class that is not static. A class that is not static also counts as raw when it is written through
/// a generic outer class without type arguments, `Outer.Inner`. A type parameter in scope hides a class of its name.
pub(super) fn raw_name(index: &TypeIndex, resolver: &Resolver, file: &SourceFile, node: Node) -> Option<String> {
    let text = file.text_of(node);
    if type_parameter(file, node, text).is_some() {
        return None;
    }
    let class = resolver.class_name(node, text)?;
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
    if node.kind() == "scoped_type_identifier" {
        crate::engine::source::named_children(node)
            .last()
            .copied()
            .unwrap_or(node)
    } else {
        node
    }
}

/// A component of a record: `record R(List items)`.
pub fn is_record_component(node: Node) -> bool {
    parent(node)
        .and_then(parent)
        .and_then(parent)
        .is_some_and(|header| header.kind() == "record_declaration")
        && parent(node).is_some_and(|holder| holder.kind() == "formal_parameter")
}
