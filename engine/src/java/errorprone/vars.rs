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
        let is_declared = |part: &Node| part.start_byte() <= usage.start_byte() && is_named(context, *part, name);
        let first = |kind: &str| {
            children(scope)
                .into_iter()
                .find(|part| part.kind() == kind && is_declared(part))
        };
        let given = || parameter(context, scope.child_by_field_name("parameters"), name);
        let found = match scope.tag() {
            "block" | "constructor_body" | "switch_block_statement_group" | "program" | "for_statement" => {
                let before =
                    |part: &Node| part.tag() == "local_variable_declaration" && part.start_byte() <= usage.start_byte();
                let declared = children(scope).into_iter().filter(before).flat_map(declarators);
                let mut declared = declared.filter(|declarator| is_named(context, *declarator, name));
                declared.next().map(Named::Variable)
            }
            "enhanced_for_statement" => {
                let is_value = scope.child_by_field_name("value") == Some(inner);
                (!is_value && is_named(context, scope, name)).then_some(Named::Other(scope))
            }
            "catch_clause" => first("catch_formal_parameter").map(Named::Other),
            "try_with_resources_statement" => {
                let resources = scope.child_by_field_name("resources").map_or_default(named_children);
                let mut resources = resources.into_iter().filter(|part| part.kind() == "resource");
                resources.find(is_declared).map(Named::Variable)
            }
            "lambda_expression" | "record_declaration" => given().map(Named::Other),
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
                pattern(context, scope, usage, name).or_else(given).map(Named::Other)
            }
            "class_body" | "interface_body" | "enum_body_declarations" | "annotation_type_body" => {
                context.scopes.field(scope, name).map(Named::Variable)
            }
            "enum_body" => {
                let mut constants = children(scope).into_iter();
                let constant = constants.find(|part| part.kind() == "enum_constant" && is_named(context, *part, name));
                constant.map(Named::Other)
            }
            _ => None,
        };
        if found.is_some() {
            return found;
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
