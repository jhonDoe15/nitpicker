//! When an instance `ThreadLocal` field cannot pile up values, so `ThreadLocalUsage` leaves it alone (#4070). Both
//! cases rest on what the file shows; anything it cannot rule out keeps the finding:
//! - every `set` of the field runs inside a `try` whose `finally` removes it (or sets `null`) in the same method, and
//!   the field is used only through `get`, `set` and `remove`, so no value outlives the call;
//! - the class owns its only instances: an enum, or a class with only private constructors, no annotation, not
//!   `Serializable` or `Cloneable`, no subclass in the file, that the file creates only in its own static fields.
use super::Context;
use crate::engine::source::{named_children, parent, walk};
use crate::java::helpers::{has_modifier, modifiers};
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The field this declarator declares is safe as an instance field.
pub fn spared(context: &Context, declaration: Node, declarator: Node) -> bool {
    let Some(class) = owner(declaration) else { return false };
    let Some(name) = context.resolver.scope.names.get(&class.id()) else { return false };
    let Some(field) = declarator.child_by_field_name("name") else { return false };
    let field = Field { class, name, text: context.text(field), declared: field.id() };
    single_instances(context, &field) || cleared_after_every_set(context, &field)
}

struct Field<'a, 't> {
    class: Node<'t>,
    name: &'a str,
    text: &'a str,
    declared: usize,
}

/// The class or enum whose body declares the field; none for an anonymous class or a record.
fn owner(declaration: Node) -> Option<Node> {
    let mut at = parent(declaration)?;
    while matches!(at.kind(), "class_body" | "enum_body" | "enum_body_declarations") {
        at = parent(at)?;
    }
    matches!(at.kind(), "class_declaration" | "enum_declaration").then_some(at)
}

/// The class that `this` stands for at a node: the nearest class or enum around it.
fn nearest_class(node: Node) -> Option<Node> {
    let mut at = parent(node)?;
    while !matches!(at.kind(), "class_body" | "enum_body") {
        at = parent(at)?;
    }
    parent(at)
}

fn single_instances(context: &Context, field: &Field) -> bool {
    let class = field.class;
    if class.kind() == "enum_declaration" {
        return true;
    }
    let annotated = modifiers(class).is_some_and(|list| named_children(list).iter().any(|part| part.kind().ends_with("annotation")));
    let index = context.resolver.index;
    let copied = index.is_subtype(field.name, "java.io.Serializable") || index.is_subtype(field.name, "java.lang.Cloneable");
    let body = class.child_by_field_name("body").map(named_children).unwrap_or_default();
    let constructors: Vec<&Node> = body.iter().filter(|member| member.kind() == "constructor_declaration").collect();
    if annotated || copied || constructors.is_empty() || !constructors.iter().all(|constructor| has_modifier(**constructor, "private")) {
        return false;
    }
    let is_class = |kind: Option<Node>| matches!(kind.and_then(|kind| context.resolver.type_node(kind)), Some(Type::Class(found, _)) if found == field.name);
    let (mut held, mut elsewhere) = (0, 0);
    walk(context.file.tree.root_node(), |node| match node.kind() {
        "object_creation_expression" if is_class(node.child_by_field_name("type")) => {
            if in_own_static_field(node, class) {
                held += 1;
            } else {
                elsewhere += 1;
            }
        }
        "class_declaration" if is_class(node.child_by_field_name("superclass").and_then(|clause| clause.named_child(0))) => elsewhere += 1,
        _ => {}
    });
    held > 0 && elsewhere == 0
}

/// Part of the initializer of a static field of `class` itself.
fn in_own_static_field(node: Node, class: Node) -> bool {
    let mut current = parent(node);
    while let Some(above) = current {
        match above.kind() {
            "field_declaration" => {
                let own = parent(above).and_then(parent).is_some_and(|holder| holder.id() == class.id());
                return own && has_modifier(above, "static");
            }
            "class_body" | "method_declaration" | "constructor_declaration" | "lambda_expression" => return false,
            _ => current = parent(above),
        }
    }
    false
}

/// Whether a node names the field: `Some(true)` for the field, `Some(false)` for another variable or something that
/// is no variable, `None` when the file does not say.
fn refers(context: &Context, field: &Field, node: Node) -> Option<bool> {
    let up = parent(node)?;
    let is = |part: &str| up.child_by_field_name(part).is_some_and(|found| found.id() == node.id());
    match node.kind() {
        "identifier" if context.text(node) == field.text => {
            let named = matches!(up.kind(), "method_invocation" | "method_declaration" | "variable_declarator" | "formal_parameter") && is("name");
            if node.id() == field.declared || named || (up.kind() == "field_access" && is("field")) {
                return Some(false);
            }
            match context.resolver.binding(node, field.text)? {
                Binding::Field(_, declaring, found) => Some(declaring.name == field.name && found.name == field.text),
                Binding::Local(_) => Some(false),
            }
        }
        "field_access" if node.child_by_field_name("field").is_some_and(|name| context.text(name) == field.text) => {
            let this = node.child_by_field_name("object").is_some_and(|object| object.kind() == "this");
            (this && nearest_class(node).is_some_and(|class| class.id() == field.class.id())).then_some(true)
        }
        _ => Some(false),
    }
}

/// `call` is `field.remove()` or `field.set(null)`.
fn clears(context: &Context, field: &Field, call: Node) -> bool {
    let name = call.child_by_field_name("name").map(|name| context.text(name)).unwrap_or_default();
    let arguments: Vec<Node> = call.child_by_field_name("arguments").map(named_children).unwrap_or_default();
    let shape = match (name, arguments.as_slice()) {
        ("remove", []) => true,
        ("set", [value]) => value.kind() == "null_literal",
        _ => false,
    };
    shape && call.child_by_field_name("object").is_some_and(|object| refers(context, field, object) == Some(true))
}

/// No lambda or class body lies between `node` and `top`.
fn in_place(node: Node, top: Node) -> bool {
    let mut current = parent(node);
    while let Some(above) = current.filter(|above| above.id() != top.id()) {
        if matches!(above.kind(), "lambda_expression" | "class_body" | "enum_body") {
            return false;
        }
        current = parent(above);
    }
    true
}

/// A `try` around `set`, in the same method, whose `finally` clears the field.
fn paired(context: &Context, field: &Field, set: Node) -> bool {
    let mut inner = set;
    let mut current = parent(set);
    while let Some(above) = current {
        match above.kind() {
            "lambda_expression" | "class_body" | "enum_body" | "method_declaration" | "constructor_declaration" => return false,
            "try_statement" | "try_with_resources_statement" if above.child_by_field_name("body").is_some_and(|body| body.id() == inner.id()) => {
                let finally = named_children(above).into_iter().find(|part| part.kind() == "finally_clause");
                let mut cleared = false;
                if let Some(finally) = finally {
                    walk(finally, |node| cleared |= node.kind() == "method_invocation" && clears(context, field, node) && in_place(node, finally));
                }
                if cleared {
                    return true;
                }
            }
            _ => {}
        }
        inner = above;
        current = parent(above);
    }
    false
}

fn cleared_after_every_set(context: &Context, field: &Field) -> bool {
    let (mut sets, mut safe) = (0, true);
    walk(field.class, |node| {
        if !safe || !matches!(node.kind(), "identifier" | "field_access") {
            return;
        }
        match refers(context, field, node) {
            Some(false) => {}
            None => safe = false,
            Some(true) => {
                let call = parent(node).filter(|up| up.kind() == "method_invocation" && up.child_by_field_name("object").is_some_and(|object| object.id() == node.id()));
                let name = call.and_then(|call| call.child_by_field_name("name")).map(|name| context.text(name)).unwrap_or_default();
                match (name, call) {
                    ("get", _) => {}
                    (_, Some(call)) if clears(context, field, call) => {}
                    ("set", Some(call)) => {
                        sets += 1;
                        safe = paired(context, field, call);
                    }
                    _ => safe = false,
                }
            }
        }
    });
    safe && sets > 0
}
