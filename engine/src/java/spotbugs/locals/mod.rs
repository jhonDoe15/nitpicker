//! Patterns about the local variables of one method: SA_LOCAL_SELF_ASSIGNMENT and
//! SA_LOCAL_SELF_ASSIGNMENT_INSTEAD_OF_FIELD (FindLocalSelfAssignment2, see `assign`),
//! and UC_USELESS_OBJECT, UC_USELESS_OBJECT_STACK and UC_USELESS_VOID_METHOD (FindUselessObjects, see `useless`).
mod assign;
pub(super) mod lambdas;
mod nothing;
mod useless;

use super::Context;
use crate::engine::source::parent;
use crate::java::helpers::body_children;
use tree_sitter::Node;

/// The pattern that waits for the whole run on objects of its classes.
pub const USELESS: &str = useless::OBJECT;

pub const PATTERNS: &[&str] = &[
    assign::SELF,
    assign::INSTEAD_OF_FIELD,
    useless::OBJECT,
    useless::STACK,
    useless::VOID,
];

/// Whether a node is the body of a class of its own: a declaration, or the body of an anonymous class.
fn nested(node: Node) -> bool {
    match node.kind() {
        "class_body" => parent(node).is_some_and(|holder| holder.kind() == "object_creation_expression"),
        kind => crate::java::types::scope::TYPE_DECLARATIONS.contains(&kind),
    }
}

pub fn locals<'a>(context: &Context<'a>, class: Node<'a>) {
    if !context.wants(PATTERNS) {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&class.id()) else {
        return;
    };
    for member in body_children(class) {
        assign::member(context, own, class, member);
        useless::member(context, member);
    }
}
