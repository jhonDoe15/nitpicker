//! The precondition of `Immutable`. Error Prone 2.50.0's `ImmutableChecker` reports:
//! - on a class (named, local or anonymous) carrying `@Immutable` or with a supertype carrying it, the annotation being
//!   `@Inherited` and looked up through every supertype;
//! - on a class whose `extends` or `implements` clause instantiates a type parameter marked `@ImmutableTypeParameter`;
//! - on a lambda or method reference whose functional interface, or a supertype of it, carries `@Immutable`, or whose
//!   interface has such a type parameter;
//! - on a method call, `new` or method reference that instantiates such a type parameter of the method, constructor
//!   or created class.
//!
//! The gate holds when the file names `Immutable` or `ImmutableTypeParameter`; declares a class whose supertypes, as
//! the index resolves them, include an `@Immutable` type or a type with an `@ImmutableTypeParameter`, or one the index
//! does not know; holds a lambda or method reference whose interface carries the annotation or such a type parameter,
//! or one the engine cannot type while some interface of the run does; or names a method, constructor or class the
//! index lists with such a type parameter. A unicode escape or a parse error makes it hold.
use super::Context;
use super::may_report::has_word;
use crate::engine::source::{children, walk};
use crate::java::types::model::flag;
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

const DECLARATIONS: &[&str] = &["class_declaration", "interface_declaration", "enum_declaration", "record_declaration"];

/// Whether a supertype of the class, or the class itself when `itself`, carries `@Immutable`, or a direct supertype
/// has an `@ImmutableTypeParameter`; an unknown supertype holds.
fn marked_above(context: &Context, class: &str, itself: bool) -> bool {
    let index = context.resolver.index;
    let Some(info) = index.get(class) else { return true };
    let direct: Vec<&String> = info.superclass.iter().chain(&info.interfaces).collect();
    if direct.iter().any(|name| index.get(name).is_some_and(|above| !above.immutable_parameters.is_empty())) {
        return true;
    }
    index.lineage(class).iter().filter(|name| itself || name.as_str() != class).any(|name| {
        name.split('&').any(|part| index.get(part).is_none_or(|above| above.flags & flag::IMMUTABLE != 0))
    })
}

/// A declared class: its own name, as the scope gives it to its body.
fn declared(context: &Context, node: Node) -> bool {
    let Some(body) = node.child_by_field_name("body") else { return true };
    let Some(own) = enclosing_type(context.file, context.resolver.scope, body) else { return true };
    marked_above(context, &own, false)
}

/// An anonymous class: the type after `new` is its supertype.
fn anonymous(context: &Context, node: Node) -> bool {
    let Some(written) = node.child_by_field_name("type") else { return true };
    match context.resolver.type_node(written) {
        Some(kind) if !kind.name().is_empty() => marked_above(context, &kind.name(), true),
        _ => true,
    }
}

/// A lambda or method reference: its functional interface, or a supertype of it, carries `@Immutable`, or the
/// interface has an `@ImmutableTypeParameter`; an interface the engine cannot tell holds.
fn functional(context: &Context, node: Node) -> bool {
    let index = context.resolver.index;
    match context.resolver.type_of(node) {
        Some(kind) if !kind.name().is_empty() => {
            let name = kind.name();
            marked_above(context, &name, true) || index.get(&name).is_none_or(|info| !info.immutable_parameters.is_empty())
        }
        _ => true,
    }
}

fn holds_at(context: &Context, node: Node) -> bool {
    let index = context.resolver.index;
    match node.kind() {
        kind if DECLARATIONS.contains(&kind) => declared(context, node),
        "object_creation_expression" => children(node).into_iter().any(|part| part.kind() == "class_body") && anonymous(context, node),
        "lambda_expression" | "method_reference" => index.immutable_interface() && functional(context, node),
        "type_identifier" | "identifier" => index.immutable_uses().contains(context.text(node)),
        _ => false,
    }
}

/// Whether `Immutable` may report in the file.
pub fn immutable(context: &Context) -> bool {
    let text = context.file.text.as_str();
    let root = context.file.tree.root_node();
    if text.contains("\\u") || root.has_error() || has_word(text, "Immutable") || has_word(text, "ImmutableTypeParameter") {
        return true;
    }
    let mut found = false;
    walk(root, |node| {
        found = found || holds_at(context, node);
    });
    found
}
