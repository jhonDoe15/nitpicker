//! Error Prone's method matchers on a class: the receiver type is the qualifier's type, or the declaring class without a qualifier.
use super::Context;
use crate::engine::nodes::java_kinds::Tag;
use crate::java::errorprone::owners::receiver_name;
use tree_sitter::Node;

/// `staticMethod().onClass(owner).namedAnyOf(names)`.
pub fn static_on_class(context: &Context, call: Node, owner: &str, names: &[&str]) -> bool {
    call.tag() == "method_invocation"
        && call
            .child_by_field_name("name")
            .is_some_and(|name| names.contains(&context.text(name)))
        && receiver_name(context, call, true).is_some_and(|found| found == owner)
}

/// `instanceMethod().onExactClass(owner).namedAnyOf(names)`.
/// A receiver that creates an anonymous class is of that class, never exactly `owner`.
pub fn instance_on_exact_class(context: &Context, call: Node, owner: &str, names: &[&str]) -> bool {
    let mut object = call.child_by_field_name("object");
    while let Some(inner) = object.filter(|object| object.tag() == "parenthesized_expression") {
        object = inner.named_child(0);
    }
    let anonymous = object.is_some_and(|object| {
        object.tag() == "object_creation_expression"
            && crate::engine::source::children(object)
                .into_iter()
                .any(|part| part.tag() == "class_body")
    });
    !anonymous
        && call.tag() == "method_invocation"
        && call
            .child_by_field_name("name")
            .is_some_and(|name| names.contains(&context.text(name)))
        && receiver_name(context, call, false).is_some_and(|found| found == owner)
}
