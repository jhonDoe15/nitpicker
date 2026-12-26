//! Checks on classes, methods and updates of variables that need their types and members.
use super::Context;
use super::finals::{considered_final, rename_variable};
use super::fix_helpers::add_modifiers;
use super::fixes::Fix;
use super::parts::{enclosing_class, preferred};
use super::qualify::qualify;
use super::symbol_key::same_symbol as same_variable;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{ancestor, children, named_children, parent};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::Binding;
use crate::java::types::model::{Type, flag};
use crate::java::types::scope::type_parameter;
use tree_sitter::Node;

mod outer;

use outer::inner_member;
pub(super) use outer::references_outer;

fn type_parameter_name(context: &Context, object: Node<'_>) -> Option<Type> {
    if !matches!(object.kind(), "identifier" | "type_identifier") {
        return None;
    }
    let name = context.text(object);
    type_parameter(context.file, object, name)?;
    if context.resolver.is_variable(object, name) {
        return None;
    }
    context
        .resolver
        .type_node(object)
        .filter(|kind| matches!(kind, Type::Class(..)))
}

pub fn type_parameter_qualifier(context: &Context, node: Node) {
    let message = "Type parameter used as type qualifier";
    match node.tag() {
        "field_access" | "method_invocation" => {
            let (Some(object), Some(member)) = (
                node.child_by_field_name("object"),
                node.child_by_field_name(if node.kind() == "field_access" { "field" } else { "name" }),
            ) else {
                return;
            };
            let Some(Type::Class(bound, _)) = type_parameter_name(context, object) else {
                return;
            };
            let name = context.text(member);
            let index = context.resolver.index;
            let owner = if node.kind() == "method_invocation" {
                index.methods(&bound, name).first().map(|(info, _)| info.name.clone())
            } else {
                index.field(&bound, name).map(|(info, _)| info.name.clone())
            };
            let Some(owner) = owner else { return };
            let end = member.end_byte();
            let fix = Fix::replace(
                node.start_byte().min(object.start_byte()),
                end,
                format!("{}.{name}", qualify(context, node, &owner)),
            );
            let at = children(node)
                .into_iter()
                .find(|part| part.kind() == ".")
                .map_or(node.start_byte(), |dot| dot.start_byte());
            context.report_fixed("TypeParameterQualifier", node, at, message, &[fix]);
        }
        "method_reference" => {
            let parts = children(node);
            let (Some(qualifier), Some(last)) = (parts.first(), parts.last()) else {
                return;
            };
            let Some(Type::Class(bound, _)) = type_parameter_name(context, *qualifier) else {
                return;
            };
            let name = context.text(*last);
            let Some((owner, _)) = context
                .resolver
                .index
                .methods(&bound, name)
                .first()
                .map(|(info, method)| (info.name.clone(), method.name.clone()))
            else {
                return;
            };
            let fix = Fix::replace(
                qualifier.start_byte(),
                qualifier.end_byte(),
                qualify(context, node, &owner),
            );
            context.report_fixed("TypeParameterQualifier", node, node.start_byte(), message, &[fix]);
        }
        _ => {}
    }
}

pub fn override_throwable_to_string(context: &Context, node: Node) {
    if node.tag() != "method_declaration" {
        return;
    }
    let Some(name) = node
        .child_by_field_name("name")
        .filter(|name| context.text(*name) == "toString")
    else {
        return;
    };
    let public = has_modifier(node, "public");
    let string = node.child_by_field_name("type").is_some_and(
        |kind| matches!(context.resolver.type_node(kind), Some(Type::Class(own, _)) if own == "java.lang.String"),
    );
    if !public || !string || !super::hierarchy::formals(node).is_empty() {
        return;
    }
    let Some(class_body) = parent(node) else { return };
    let Some(class) = enclosing_class(context, node) else {
        return;
    };
    if !context.resolver.index.is_subtype(&class, "java.lang.Throwable") {
        return;
    }
    let has_message = children(class_body).into_iter().any(|member| {
        member.kind() == "method_declaration"
            && member
                .child_by_field_name("name")
                .is_some_and(|own| context.text(own) == "getMessage")
    });
    if has_message {
        return;
    }
    let fix = Fix::replace(name.start_byte(), name.end_byte(), "getMessage");
    context.report_fixed(
        "OverrideThrowableToString",
        node,
        name.start_byte(),
        "To return a custom message with a Throwable class, one should override getMessage() instead of toString().",
        &[fix],
    );
}

pub fn try_with_resources_variable(context: &Context, node: Node) {
    if node.tag() != "try_with_resources_statement" {
        return;
    }
    let resources = node.child_by_field_name("resources").map_or_default(named_children);
    for resource in resources {
        let (Some(name), Some(value)) = (
            resource.child_by_field_name("name"),
            resource.child_by_field_name("value"),
        ) else {
            continue;
        };
        if resource.child_by_field_name("type").is_none()
            || !(value.kind() == "this" || (value.kind() == "identifier" && considered_final(context, value)))
        {
            continue;
        }
        let used = context.text(value);
        let mut fix = Fix::replace(resource.start_byte(), value.end_byte(), used);
        if let Some(body) = node.child_by_field_name("body") {
            let local = super::finals::Local {
                name,
                declaration: resource,
                initialized: true,
                scope: node,
            };
            let _ = body;
            fix = fix.merged(rename_variable(context, &local, context.text(name), used, false));
        }
        context.report_fixed(
            "TryWithResourcesVariable",
            resource,
            name.start_byte(),
            "This variable is unnecessary, the try-with-resources resource can be a reference to a final or effectively final variable",
            &[fix],
        );
    }
}

fn volatile(context: &Context, expression: Node) -> bool {
    let expression = crate::java::types::expr::unwrap(expression);
    match expression.kind() {
        "identifier" => {
            matches!(
                context.resolver.binding(expression, context.text(expression)),
                Some(Binding::Field(_, _, field)) if field.flags & flag::VOLATILE != 0
            )
        }
        "field_access" => {
            let (Some(object), Some(field)) = (
                expression.child_by_field_name("object"),
                expression.child_by_field_name("field"),
            ) else {
                return false;
            };
            let owner = match context.resolver.receiver(object) {
                Some(crate::java::types::expr::Receiver::Static(owner)) => owner,
                Some(crate::java::types::expr::Receiver::Value(Type::Class(owner, _))) => owner,
                _ if object.kind() == "this" => match enclosing_class(context, expression) {
                    Some(owner) => owner,
                    None => return false,
                },
                _ => return false,
            };
            context
                .resolver
                .index
                .field(&owner, context.text(field))
                .is_some_and(|(_, field)| field.flags & flag::VOLATILE != 0)
        }
        _ => false,
    }
}

fn in_synchronized(node: Node) -> bool {
    if ancestor(node, &["synchronized_statement"]).is_some() {
        return true;
    }
    ancestor(node, &["method_declaration", "constructor_declaration"])
        .is_some_and(|method| has_modifier(method, "synchronized"))
}

pub fn non_atomic_volatile_update(context: &Context, node: Node) {
    let message = "This update of a volatile variable is non-atomic";
    match node.tag() {
        "update_expression" => {
            let Some(operand) = node.named_child(0) else { return };
            if volatile(context, operand) && !in_synchronized(node) {
                context.report_fixed("NonAtomicVolatileUpdate", node, preferred(node), message, &[]);
            }
        }
        "assignment_expression" => {
            let (Some(left), Some(right), Some(operator)) = (
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
                node.child_by_field_name("operator"),
            ) else {
                return;
            };
            if !volatile(context, left) || in_synchronized(node) {
                return;
            }
            let op = context.text(operator);
            let hit = match op {
                "+=" | "-=" => true,
                "=" => {
                    right.kind() == "binary_expression"
                        && right
                            .child_by_field_name("operator")
                            .is_some_and(|inner| matches!(context.text(inner), "+" | "-"))
                        && [right.child_by_field_name("left"), right.child_by_field_name("right")]
                            .into_iter()
                            .flatten()
                            .any(|side| same_variable(context, side, left))
                }
                _ => false,
            };
            if hit {
                context.report_fixed("NonAtomicVolatileUpdate", node, operator.start_byte(), message, &[]);
            }
        }
        _ => {}
    }
}

/// A constructor with a receiver parameter (`In(Outer Outer.this)`) names the enclosing instance, which a static class has none of.
fn declares_receiver(class: Node) -> bool {
    let Some(body) = class.child_by_field_name("body") else {
        return false;
    };
    named_children(body)
        .into_iter()
        .filter(|member| member.kind() == "constructor_declaration")
        .any(|constructor| {
            constructor.child_by_field_name("parameters").is_some_and(|list| {
                children(list)
                    .iter()
                    .any(|parameter| parameter.kind() == "receiver_parameter")
            })
        })
}

/// Before Java 16 a class inside an inner or local class cannot be static: `class` is one when it is a class that is
/// neither static nor top-level nor a member of an interface.
fn inner_or_local(class: Node) -> bool {
    class.kind() == "class_declaration"
        && !has_modifier(class, "static")
        && !matches!(
            parent(class).map(|holder| holder.kind()),
            Some("program" | "interface_body" | "annotation_type_body")
        )
}

pub fn class_can_be_static(context: &Context, node: Node) {
    if node.tag() != "class_declaration" || has_modifier(node, "static") {
        return;
    }
    let holds_static = |outer: &Node| may_hold_static(*outer, context.resolver.index.source_level);
    if outer_declaration(node).filter(holds_static).is_none() {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&node.id()) else {
        return;
    };
    let made_static = super::compiled::static_class(context, node);
    let compiled = || super::compiled::class(context, own);
    if made_static && !compiled().is_some_and(super::compiled::keeps_outer_instance)
        || needs_outer(context, node, own)
        || compiled().is_some_and(|compiled| super::compiled::this_in_members(context, compiled))
        || super::keep::should_keep(context, node, super::keep::CLASSES)
        || is_refaster_template(context, node)
    {
        return;
    }
    let keyword = children(node).into_iter().find(|part| part.kind() == "class");
    let at = keyword.unwrap_or(node).start_byte();
    let message = "Inner class is non-static but does not reference enclosing class";
    if made_static {
        return context.report("ClassCanBeStatic", node, at, message);
    }
    let fix = add_modifiers(Fix::new(), node, &["static"]);
    context.report_fixed("ClassCanBeStatic", node, at, message, &[fix]);
}

fn outer_declaration(class: Node) -> Option<Node> {
    let body = parent(class)?;
    match body.kind() {
        "class_body" => parent(body),
        "enum_body_declarations" => parent(parent(body)?),
        _ => None,
    }
}

/// Whether a member class of `outer` may be static.
fn may_hold_static(outer: Node, source_level: u32) -> bool {
    let is_known = match outer.kind() {
        "enum_declaration" | "record_declaration" => true,
        "class_declaration" => matches!(
            parent(outer).map(|up| up.kind()),
            Some(
                "program"
                    | "class_body"
                    | "interface_body"
                    | "enum_body"
                    | "annotation_type_body"
                    | "block"
                    | "switch_block_statement_group"
                    | "constructor_body"
            )
        ),
        _ => false,
    };
    is_known && (source_level >= 16 || !inner_or_local(outer))
}

/// Whether the class names its enclosing instance, or extends a class that has one.
fn needs_outer(context: &Context, class: Node, own: &str) -> bool {
    let extended = class
        .child_by_field_name("superclass")
        .and_then(|clause| clause.named_child(0))
        .and_then(|kind| context.resolver.type_node(kind));
    declares_receiver(class)
        || extended.is_some_and(|extended| inner_member(context, &extended.name()).is_some())
        || references_outer(context, class, own)
}

fn is_refaster_template(context: &Context, class: Node) -> bool {
    let template = "com.google.errorprone.refaster.annotation.BeforeTemplate";
    let outer = outer_declaration(class).and_then(|outer| outer.child_by_field_name("body"));
    let siblings = outer.map_or_default(named_children);
    let mut annotations = siblings
        .iter()
        .flat_map(|member| context.resolver.annotation_names(*member));
    annotations.any(|name| name == template)
}
