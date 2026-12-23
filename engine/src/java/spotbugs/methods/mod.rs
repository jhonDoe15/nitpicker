//! Patterns that judge one method as a whole: NP_BOOLEAN_RETURN_NULL, NP_OPTIONAL_RETURN_NULL and
//! NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT and NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE from what it
//! returns or dereferences, HSM_HIDING_METHOD from its
//! declaration and the class's supertypes, and NN_NAKED_NOTIFY from the instructions javac writes for it.
mod booleans;
mod documented;
mod equals;
mod hiding;
mod marked_params;
mod relaxing;
pub(crate) mod notify;

use super::Context;
use crate::engine::source::{children, named_children};
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

/// The methods and lambdas of a class, without those of classes declared inside it.
fn bodies<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    for part in children(node) {
        if part.kind() == "class_body" || part.kind() == "enum_body" || TYPE_DECLARATIONS.contains(&part.kind()) {
            continue;
        }
        if matches!(part.kind(), "method_declaration" | "lambda_expression") {
            out.push(part);
        }
        bodies(part, out);
    }
}

/// The class body of a declaration or of the `new` expression or enum constant carrying an anonymous class.
fn body_of(class: Node) -> Option<Node> {
    class.child_by_field_name("body").or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"))
}

/// The first statement of a body that does something: not a comment, not a bare declaration.
pub(super) fn first_statement(body: Node) -> Option<Node> {
    named_children(body).into_iter().find(|statement| {
        let declared_only = statement.kind() == "local_variable_declaration"
            && named_children(*statement).iter().filter(|part| part.kind() == "variable_declarator").all(|part| part.child_by_field_name("value").is_none());
        !statement.kind().ends_with("comment") && !declared_only
    })
}

pub fn methods<'a>(context: &Context<'a>, class: Node<'a>) {
    hiding::check(context, class);
    notify::check(context, class);
    relaxing::check(context, class);
}

pub fn method_patterns<'a>(context: &Context<'a>, class: Node<'a>) {
    if !context.wants(&[booleans::PATTERN, booleans::OPTIONAL, equals::PATTERN, marked_params::PATTERN]) {
        return;
    }
    let Some(body) = body_of(class) else { return };
    let Some(own) = context.resolver.scope.names.get(&class.id()) else { return };
    let mut found = Vec::new();
    for member in children(body) {
        if member.kind() == "enum_body_declarations" {
            children(member).into_iter().for_each(|inner| collect(inner, &mut found));
        } else {
            collect(member, &mut found);
        }
    }
    for node in found {
        if node.kind() != "constructor_declaration" {
            booleans::boolean_null(context, own, node);
        }
        if node.kind() == "method_declaration" {
            equals::equals_null(context, own, node);
        }
        if matches!(node.kind(), "method_declaration" | "constructor_declaration") {
            marked_params::marked_nullable(context, own, node);
        }
    }
}

fn collect<'a>(member: Node<'a>, found: &mut Vec<Node<'a>>) {
    if TYPE_DECLARATIONS.contains(&member.kind()) {
        return;
    }
    if matches!(member.kind(), "method_declaration" | "constructor_declaration") {
        found.push(member);
    }
    bodies(member, found);
}
