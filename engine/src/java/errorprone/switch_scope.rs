//! Which variable a name inside a switch stands for: a declaration between the name and the switch, or a field a
//! nested class inherits, can stand in for the variable declared outside.
use super::Context;
use super::switch_fixes::is_variable_use;
use crate::engine::source::{children, parent, walk};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// Whether the class a body belongs to inherits a field of that name from the class it extends.
fn inherits(context: &Context, body: Node, wanted: &str) -> bool {
    let Some(holder) = parent(body) else { return false };
    let extended = match holder.kind() {
        "object_creation_expression" => context.resolver.type_of(holder),
        "class_declaration" => holder
            .child_by_field_name("superclass")
            .and_then(|clause| clause.named_child(0))
            .and_then(|written| context.resolver.type_node(written)),
        _ => None,
    };
    let Some(Type::Class(class, _)) = extended else {
        return false;
    };
    context.resolver.index.field(&class, wanted).is_some()
}

/// Whether a node declares the name for what follows it in `holder`, or for all of `holder`.
fn declares_in(context: &Context, holder: Node, before: usize, wanted: &str) -> bool {
    let named = |node: Node| {
        node.child_by_field_name("name")
            .is_some_and(|name| context.text(name) == wanted)
    };
    let declarators = |node: Node| {
        children(node)
            .into_iter()
            .any(|part| part.kind() == "variable_declarator" && named(part))
    };
    match holder.kind() {
        "block" | "constructor_body" | "switch_block_statement_group" => children(holder)
            .into_iter()
            .any(|part| part.kind() == "local_variable_declaration" && part.start_byte() < before && declarators(part)),
        "class_body" => {
            children(holder)
                .into_iter()
                .any(|part| part.kind() == "field_declaration" && declarators(part))
                || inherits(context, holder, wanted)
        }
        "for_statement" => holder
            .child_by_field_name("init")
            .is_some_and(|init| init.kind() == "local_variable_declaration" && declarators(init)),
        "enhanced_for_statement"
        | "catch_clause"
        | "try_with_resources_statement"
        | "lambda_expression"
        | "method_declaration"
        | "constructor_declaration" => {
            let mut found = false;
            walk(holder, |node| {
                found |= node.kind() == "identifier"
                    && context.text(node) == wanted
                    && declares(node)
                    && owner(node).is_some_and(|at| at.id() == holder.id());
            });
            found
        }
        _ => false,
    }
}

/// The node whose scope a declared parameter, resource or loop variable belongs to.
fn owner(identifier: Node) -> Option<Node> {
    let mut above = parent(identifier);
    while let Some(at) = above {
        if matches!(
            at.kind(),
            "enhanced_for_statement"
                | "catch_clause"
                | "try_with_resources_statement"
                | "lambda_expression"
                | "method_declaration"
                | "constructor_declaration"
        ) {
            return Some(at);
        }
        if matches!(at.kind(), "block" | "class_body") {
            return None;
        }
        above = parent(at);
    }
    None
}

/// Whether a use of the name inside the case stands for the variable an earlier case declared: no declaration of the
/// same name between it and the switch covers it.
pub(super) fn uses_original(context: &Context, use_site: Node, switch: Node, wanted: &str) -> bool {
    let mut inner = use_site;
    let mut above = parent(use_site);
    while let Some(at) = above {
        if at.id() == switch.id() {
            return true;
        }
        if declares_in(context, at, inner.start_byte(), wanted) {
            return false;
        }
        inner = at;
        above = parent(at);
    }
    true
}

/// Whether an identifier names a variable where it is declared.
pub(super) fn declares(identifier: Node) -> bool {
    parent(identifier).is_some_and(|holder| {
        matches!(
            holder.kind(),
            "variable_declarator"
                | "formal_parameter"
                | "catch_formal_parameter"
                | "resource"
                | "enhanced_for_statement"
                | "lambda_expression"
                | "inferred_parameters"
                | "type_pattern"
                | "record_pattern_component"
        ) && !is_variable_use(identifier)
    })
}
