//! Whether SpotBugs' `UnreadFields` records a field as read: every `getfield` counts except a plain
//! `this.f = this.f` self-assignment whose value is discarded.
use super::super::super::Context;
use crate::engine::source::{parent, walk};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::Type;
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

fn enclosing_class<'a>(context: &Context<'a>, mut node: Node<'_>) -> Option<&'a str> {
    while let Some(holder) = parent(node) {
        if TYPE_DECLARATIONS.contains(&holder.kind())
            || (node.kind() == "class_body" && matches!(holder.kind(), "object_creation_expression" | "enum_constant"))
        {
            return context.resolver.scope.names.get(&holder.id()).map(String::as_str);
        }
        node = holder;
    }
    None
}

fn through_own_this(context: &Context, own: &str, object: Node) -> bool {
    let object = unwrap(object);
    if object.kind() == "this" {
        return enclosing_class(context, object) == Some(own);
    }
    if object.kind() == "field_access" {
        return object
            .child_by_field_name("field")
            .is_some_and(|field| field.kind() == "this")
            && enclosing_class(context, object) == Some(own)
            && context
                .resolver
                .type_of(object)
                .is_some_and(|kind| kind.erased().name() == own);
    }
    object.kind() == "cast_expression"
        && object
            .child_by_field_name("value")
            .map(unwrap)
            .is_some_and(|value| value.kind() == "this")
        && enclosing_class(context, object) == Some(own)
        && context
            .resolver
            .type_of(object)
            .is_some_and(|kind| kind.erased().name() == own)
}

fn accesses_field(context: &Context, own: &str, field_name: &str, node: Node) -> Option<bool> {
    match node.kind() {
        "identifier" => {
            if context.text(node) != field_name || super::hidden::bound_by_pattern(context, node) {
                return None;
            }
            if parent(node).is_some_and(|holder| {
                (holder.kind() == "field_access"
                    && holder.child_by_field_name("field").is_some_and(|f| f.id() == node.id()))
                    || (holder.kind() == "method_invocation"
                        && holder.child_by_field_name("name").is_some_and(|n| n.id() == node.id()))
                    || (matches!(
                        holder.kind(),
                        "variable_declarator"
                            | "formal_parameter"
                            | "catch_formal_parameter"
                            | "method_declaration"
                            | "constructor_declaration"
                            | "class_declaration"
                            | "interface_declaration"
                            | "enum_declaration"
                            | "record_declaration"
                            | "annotation_type_declaration"
                            | "type_parameter"
                            | "labeled_statement"
                            | "break_statement"
                            | "continue_statement"
                            | "type_pattern"
                            | "scoped_identifier"
                            | "scoped_type_identifier"
                    ) && holder.child_by_field_name("name").is_none_or(|n| n.id() == node.id()))
                    || (holder.kind() == "instanceof_expression"
                        && holder.child_by_field_name("name").is_some_and(|n| n.id() == node.id()))
            }) {
                return None;
            }
            match context.resolver.binding(node, field_name) {
                Some(Binding::Field(_, declaring, field)) if declaring.name == own && field.name == field_name => {
                    Some(enclosing_class(context, node) == Some(own))
                }
                _ => None,
            }
        }
        "field_access" => {
            let field = node.child_by_field_name("field")?;
            if context.text(field) != field_name {
                return None;
            }
            let object = node.child_by_field_name("object")?;
            let through_this = through_own_this(context, own, object);
            let class = if through_this {
                own.to_string()
            } else {
                match context.resolver.type_of(object)?.erased() {
                    Type::Class(class, _) => class,
                    _ => return None,
                }
            };
            let (declaring, declared) = context.resolver.index.field(&class, field_name)?;
            (declaring.name == own && declared.name == field_name).then_some(through_this)
        }
        _ => None,
    }
}

fn is_plain_lhs(context: &Context, node: Node) -> bool {
    let mut at = node;
    while let Some(holder) = parent(at).filter(|holder| holder.kind() == "parenthesized_expression") {
        at = holder;
    }
    let Some(assign) = parent(at).filter(|holder| holder.kind() == "assignment_expression") else {
        return false;
    };
    let plain = assign
        .child_by_field_name("operator")
        .is_some_and(|op| context.text(op) == "=");
    let is_left = assign
        .child_by_field_name("left")
        .is_some_and(|left| left.id() == at.id());
    plain && is_left
}

/// Whether `node` is the right-hand side of a discarded `this.f = this.f` self-assignment,
/// which `UnreadFields` does not record in `readFields`.
fn is_self_assignment(context: &Context, own: &str, field_name: &str, node: Node) -> bool {
    let mut at = node;
    while let Some(holder) = parent(at).filter(|holder| holder.kind() == "parenthesized_expression") {
        at = holder;
    }
    let Some(assign) = parent(at).filter(|holder| holder.kind() == "assignment_expression") else {
        return false;
    };
    let plain = assign
        .child_by_field_name("operator")
        .is_some_and(|op| context.text(op) == "=");
    let is_right = assign
        .child_by_field_name("right")
        .is_some_and(|right| right.id() == at.id());
    let discarded =
        parent(assign).is_some_and(|holder| matches!(holder.kind(), "expression_statement" | "for_statement"));
    if !plain || !is_right || !discarded {
        return false;
    }
    let Some(left) = assign.child_by_field_name("left").map(unwrap) else {
        return false;
    };
    accesses_field(context, own, field_name, left) == Some(true)
        && accesses_field(context, own, field_name, node) == Some(true)
}

/// Whether `UnreadFields` records `(own, field_name)` as read, given an uninitialized read at `read_node`.
pub fn field_is_read(context: &Context, own: &str, field_name: &str, read_node: Node) -> bool {
    if !is_self_assignment(context, own, field_name, read_node) {
        return true;
    }
    let mut found = false;
    walk(context.file.tree.root_node(), |node| {
        if found || !matches!(node.kind(), "identifier" | "field_access") {
            return;
        }
        if accesses_field(context, own, field_name, node).is_some()
            && !is_plain_lhs(context, node)
            && !is_self_assignment(context, own, field_name, node)
        {
            found = true;
        }
    });
    found
}
