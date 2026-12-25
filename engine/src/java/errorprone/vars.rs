//! Which declaration in the file a plain name stands for.
use super::Context;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, named_children, parent};
use crate::java::helpers::declarators;
use tree_sitter::Node;

/// What a name was found to be.
#[derive(Clone, Copy)]
pub enum Named<'t> {
    /// A local variable, resource or field with its declarator (the resource itself for a resource).
    Variable(Node<'t>),
    /// A parameter, loop variable, pattern variable or record component.
    Other(Node<'t>),
}

fn is_named(context: &Context, holder: Node, name: &str) -> bool {
    holder
        .child_by_field_name("name")
        .is_some_and(|written| context.text(written) == name)
}

fn parameter<'t>(context: &Context, list: Option<Node<'t>>, name: &str) -> Option<Node<'t>> {
    let list = list?;
    if list.kind() == "identifier" {
        return (context.text(list) == name).then_some(list);
    }
    named_children(list).into_iter().find(|part| match part.kind() {
        "identifier" => context.text(*part) == name,
        "formal_parameter" | "catch_formal_parameter" => is_named(context, *part, name),
        "spread_parameter" => named_children(*part)
            .iter()
            .any(|inner| inner.kind() == "variable_declarator" && is_named(context, *inner, name)),
        _ => false,
    })
}

fn pattern<'t>(context: &Context<'t>, scope: Node, usage: Node, name: &str) -> Option<Node<'t>> {
    let inside = |node: &Node| node.start_byte() >= scope.start_byte() && node.end_byte() <= scope.end_byte();
    let binds = |node: &Node| match node.tag() {
        "instanceof_expression" => is_named(context, *node, name),
        _ => named_children(*node)
            .last()
            .is_some_and(|last| last.kind() == "identifier" && context.text(*last) == name),
    };
    let listed = context.scopes.patterns(name).iter().rev().copied();
    listed
        .filter(inside)
        .find(|node| node.start_byte() < usage.start_byte() && binds(node))
}

/// The declaration a plain name reads, when the file holds it.
pub fn named<'t>(context: &Context<'t>, usage: Node<'t>) -> Option<Named<'t>> {
    let name = context.text(usage);
    let mut inner = usage;
    while let Some(scope) = parent(inner) {
        match scope.tag() {
            "block" | "constructor_body" | "switch_block_statement_group" | "program" => {
                for statement in children(scope) {
                    if statement.tag() != "local_variable_declaration" || statement.start_byte() > usage.start_byte() {
                        continue;
                    }
                    if let Some(found) = declarators(statement)
                        .into_iter()
                        .find(|declarator| is_named(context, *declarator, name))
                    {
                        return Some(Named::Variable(found));
                    }
                }
            }
            "for_statement" => {
                for part in children(scope)
                    .into_iter()
                    .filter(|part| part.kind() == "local_variable_declaration")
                {
                    if let Some(found) = declarators(part)
                        .into_iter()
                        .find(|declarator| is_named(context, *declarator, name))
                    {
                        return Some(Named::Variable(found));
                    }
                }
            }
            "enhanced_for_statement" => {
                if is_named(context, scope, name)
                    && scope
                        .child_by_field_name("value")
                        .is_none_or(|value| value.id() != inner.id())
                {
                    return Some(Named::Other(scope));
                }
            }
            "catch_clause" => {
                if let Some(found) = children(scope)
                    .into_iter()
                    .find(|part| part.kind() == "catch_formal_parameter" && is_named(context, *part, name))
                {
                    return Some(Named::Other(found));
                }
            }
            "try_with_resources_statement" => {
                let resources = scope
                    .child_by_field_name("resources")
                    .map(named_children)
                    .unwrap_or_default();
                if let Some(found) = resources.into_iter().find(|part| {
                    part.kind() == "resource"
                        && part.start_byte() <= usage.start_byte()
                        && is_named(context, *part, name)
                }) {
                    return Some(Named::Variable(found));
                }
            }
            "lambda_expression" => {
                if let Some(found) = parameter(context, scope.child_by_field_name("parameters"), name) {
                    return Some(Named::Other(found));
                }
            }
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
                if let Some(found) = pattern(context, scope, usage, name) {
                    return Some(Named::Other(found));
                }
                if let Some(found) = parameter(context, scope.child_by_field_name("parameters"), name) {
                    return Some(Named::Other(found));
                }
            }
            "class_body" | "interface_body" | "enum_body_declarations" | "annotation_type_body" => {
                if let Some(found) = context.scopes.field(scope, name) {
                    return Some(Named::Variable(found));
                }
            }
            "enum_body" => {
                for member in children(scope)
                    .into_iter()
                    .filter(|member| member.kind() == "enum_constant")
                {
                    if is_named(context, member, name) {
                        return Some(Named::Other(member));
                    }
                }
            }
            "record_declaration" => {
                if let Some(found) = parameter(context, scope.child_by_field_name("parameters"), name) {
                    return Some(Named::Other(found));
                }
            }
            _ => {}
        }
        inner = scope;
    }
    None
}

/// The name node of a declaration; a varargs parameter keeps it in its declarator.
pub fn declared_name(declaration: Node<'_>) -> Option<Node<'_>> {
    match declaration.kind() {
        "spread_parameter" => {
            let declarator = named_children(declaration)
                .into_iter()
                .find(|part| part.kind() == "variable_declarator")?;
            declarator.child_by_field_name("name")
        }
        _ => declaration.child_by_field_name("name"),
    }
}
