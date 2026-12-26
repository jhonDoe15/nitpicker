//! Reads that can only see the reading thread's own write (#4058): `copy.done`, an instance field, where `copy` is a
//! local the method set to `new` of the class itself and uses only for its fields and the class's own methods, so no
//! other thread holds the object. That stands only while the class never lets an instance of itself out: no `this`
//! other than as the object of a field or call (or in `this(...)`), no lambda, method reference, inner, anonymous or
//! local class, and no unqualified, `this` or `super` call to anything but its own or a static method, so not an
//! inherited `start()`. What remains: a superclass whose constructor hands the object to another thread.
use super::super::Context;
use super::{Method, entries};
use crate::engine::source::{parent, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::model::flag;
use std::collections::HashSet;
use tree_sitter::Node;

/// Whether `node` is the `object` part of its parent: `node.field` or `node.call()`.
fn receiver_of(node: Node<'_>) -> Option<Node<'_>> {
    parent(node).filter(|holder| {
        matches!(holder.kind(), "field_access" | "method_invocation")
            && holder
                .child_by_field_name("object")
                .is_some_and(|object| object.id() == node.id())
    })
}

/// Whether a call runs a method the class itself declares.
fn declared_here(context: &Context, own: &str, call: Node) -> bool {
    context
        .resolver
        .resolve_call(call)
        .is_some_and(|call| call.declaring == own)
}

/// Whether an unqualified, `this` or `super` call is sure not to hand the object on: the class's own method, or a
/// static one, which gets no object it is not passed.
fn keeps_itself(context: &Context, own: &str, call: Node) -> bool {
    context
        .resolver
        .resolve_call(call)
        .is_some_and(|call| call.declaring == own || call.method.flags & flag::STATIC != 0)
}

/// Whether the class can hand an instance of itself to other code.
fn lets_out(context: &Context, own: &str, body: Node) -> bool {
    if entries::spawns(body) {
        return true;
    }
    let mut out = false;
    walk(body, |node| {
        out |= match node.kind() {
            "this" => {
                receiver_of(node).is_none()
                    && parent(node).is_none_or(|holder| holder.kind() != "explicit_constructor_invocation")
            }
            "method_invocation" => {
                let on_itself = node
                    .child_by_field_name("object")
                    .is_none_or(|object| matches!(object.kind(), "this" | "super"));
                on_itself && !keeps_itself(context, own, node)
            }
            "class_declaration" => !has_modifier(node, "static"),
            _ => false,
        };
    });
    out
}

/// The name of a local declared as `new` of the class itself.
fn made_here<'a>(context: &Context<'a>, own: &str, declarator: Node<'a>) -> Option<&'a str> {
    let value = declarator
        .child_by_field_name("value")
        .filter(|value| value.kind() == "object_creation_expression")?;
    let made = context.resolver.type_node(value.child_by_field_name("type")?)?;
    let name = declarator.child_by_field_name("name")?;
    matches!(made.erased(), crate::java::types::model::Type::Class(class, _) if class == own)
        .then(|| context.file.text_of(name))
}

/// Whether the field accessed is a `static` one, which every instance shares.
fn shared_by_all(context: &Context, own: &str, access: Node) -> bool {
    let field = access.child_by_field_name("field").map(|field| context.text(field));
    field
        .and_then(|field| context.resolver.index.field(own, field))
        .is_some_and(|(_, field)| field.flags & flag::STATIC != 0)
}

/// The reads of instance fields through the local `name` in its scope, or nothing when the object is used for
/// anything else there.
fn kept<'a>(context: &Context<'a>, own: &str, declarator: Node<'a>, name: &str) -> Vec<usize> {
    let mut reads = Vec::new();
    let Some(scope) = parent(declarator).and_then(parent) else {
        return reads;
    };
    let mut escapes = false;
    walk(scope, |node| {
        if node.kind() != "identifier" || node.start_byte() < declarator.start_byte() || context.text(node) != name {
            return;
        }
        let part_of = |holder: Node, field: &str| {
            holder
                .child_by_field_name(field)
                .is_some_and(|child| child.id() == node.id())
        };
        if parent(node).is_some_and(|holder| {
            (holder.id() == declarator.id() && part_of(holder, "name"))
                || (holder.kind() == "field_access" && part_of(holder, "field"))
                || (holder.kind() == "method_invocation" && part_of(holder, "name"))
        }) {
            return;
        }
        match receiver_of(node) {
            Some(holder) if holder.kind() == "field_access" => {
                if !shared_by_all(context, own, holder) {
                    reads.push(holder.id());
                }
            }
            Some(holder) => escapes |= !declared_here(context, own, holder),
            None => escapes = true,
        }
    });
    if escapes { Vec::new() } else { reads }
}

pub fn reads<'a>(context: &Context<'a>, own: &str, body: Node<'a>, methods: &[Method<'a>]) -> HashSet<usize> {
    let mut found = HashSet::new();
    let locals: Vec<Node<'a>> = methods
        .iter()
        .flat_map(|method| method.nodes.iter().copied())
        .filter(|node| node.kind() == "variable_declarator" && made_here(context, own, *node).is_some())
        .collect();
    if locals.is_empty() || lets_out(context, own, body) {
        return found;
    }
    for declarator in locals {
        if let Some(name) = made_here(context, own, declarator) {
            found.extend(kept(context, own, declarator, name));
        }
    }
    found
}
