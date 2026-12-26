//! What javac infers for a type parameter of a method at a call.
use super::super::Context;
use crate::java::types::model::{Method, Type, mentions};
use tree_sitter::Node;

/// What javac makes of a method type parameter at a call, as Error Prone reads it from the call's method type.
pub enum Inferred {
    Known(Type),
    /// Error Prone finds no type to enforce, as when the method's signature does not mention the parameter.
    Silent,
    Unknown,
}

/// Whether the argument's type stands on its own, not decided by the parameter it is passed to.
fn standalone(context: &Context, argument: Node) -> bool {
    let argument = crate::java::types::expr::unwrap(argument);
    match argument.kind() {
        "lambda_expression" | "method_reference" | "ternary_expression" | "switch_expression" => false,
        "object_creation_expression" => {
            let anonymous = crate::engine::source::named_children(argument)
                .iter()
                .any(|part| part.kind() == "class_body");
            !anonymous
                && argument
                    .child_by_field_name("type")
                    .is_none_or(|kind| !context.text(kind).replace(char::is_whitespace, "").ends_with("<>"))
        }
        "method_invocation" => {
            let captured = argument
                .child_by_field_name("object")
                .and_then(|object| context.resolver.type_of(object))
                .is_some_and(|kind| !open_free(&kind));
            if captured {
                return false;
            }
            let Some(called) = context.resolver.resolve_call(argument) else {
                return false;
            };
            let method = &called.method;
            argument.child_by_field_name("type_arguments").is_some()
                || !method
                    .type_parameters
                    .iter()
                    .any(|name| mentions(&method.generic_returns, name))
        }
        _ => true,
    }
}

/// The type javac infers for the method type parameter `name` at the call, outside classes and methods that declare
/// type parameters (the engine reads their uses as bounds). Known where the call gives it explicitly,
/// or where every parameter that mentions it is the bare type variable and the arguments there all have one same
/// standalone type: javac then infers that type, boxed. `null` arguments add nothing; with nothing else, an
/// unbounded parameter stands for `Object`.
pub fn inferred(context: &Context, node: Node, method: &Method, name: &str, list: &[Node]) -> Inferred {
    let place = method
        .type_parameters
        .iter()
        .position(|parameter| parameter == name)
        .unwrap_or_default();
    if let Some(given) = node.child_by_field_name("type_arguments") {
        let written = crate::engine::source::named_children(given);
        let kind = written.get(place).and_then(|kind| context.resolver.type_node(*kind));
        return kind
            .filter(|kind| {
                open_free(kind)
                    && !kind.mentions_variable()
                    && !written.get(place).is_some_and(|node| context.text(*node).contains('?'))
            })
            .map_or(Inferred::Unknown, Inferred::Known);
    }
    let in_parameters = method.generic_parameters.iter().any(|kind| mentions(kind, name));
    if !in_parameters
        && !mentions(&method.generic_returns, name)
        && !method.throws.iter().any(|kind| mentions(kind, name))
    {
        return Inferred::Silent;
    }
    let bare_return = matches!(&method.generic_returns, Type::Variable(found) if found == name);
    if !in_parameters || (mentions(&method.generic_returns, name) && !bare_return) {
        return Inferred::Unknown;
    }
    if super::super::assert_throws_types::generic_scope(node) {
        return Inferred::Unknown;
    }
    let mut found: Option<Type> = None;
    let last = method.generic_parameters.len().saturating_sub(1);
    for (at, kind) in method.generic_parameters.iter().enumerate() {
        if !mentions(kind, name) {
            continue;
        }
        let bare = matches!(kind, Type::Variable(found) if found == name);
        if !bare || (method.varargs && at == last) || list.len() != method.generic_parameters.len() {
            return Inferred::Unknown;
        }
        let argument = list[at];
        if crate::java::types::expr::unwrap(argument).kind() == "null_literal" {
            continue;
        }
        if !standalone(context, argument) {
            return Inferred::Unknown;
        }
        let Some(kind) = context.resolver.type_of(argument).map(Type::boxed) else {
            return Inferred::Unknown;
        };
        if kind.mentions_variable()
            || matches!(kind, Type::Null)
            || !open_free(&kind)
            || found.as_ref().is_some_and(|known| *known != kind)
        {
            return Inferred::Unknown;
        }
        found = Some(kind);
    }
    let object = Type::class("java.lang.Object");
    let unbounded = method.type_bounds.get(place).is_none_or(|bound| *bound == object);
    match found {
        Some(kind) => Inferred::Known(kind),
        None if unbounded => Inferred::Known(object),
        None => Inferred::Unknown,
    }
}

/// Whether the type has no wildcard among its arguments: a captured type prints in ways the engine does not follow.
fn open_free(kind: &Type) -> bool {
    match kind {
        Type::Class(_, given) => given.iter().all(|part| !part.is_wildcard() && open_free(part)),
        Type::Array(element) => open_free(element),
        Type::Wildcard | Type::Bounded(..) => false,
        _ => true,
    }
}
