//! A raw class literal such as `List.class` passed as `Class<T>`: javac fixes `T` to the raw class and converts
//! nothing, where nothing else in the call can ask for a conversion of a value to a type that holds that `T`.
use super::super::super::Unchecked;
use super::super::super::varargs::{arguments, variables};
use super::absorbed::{result_fine, rival};
use crate::java::types::expr::{Call, unwrap};
use crate::java::types::model::{Method, OBJECT, Type};
use tree_sitter::Node;

const CLASS: &str = "java.lang.Class";

pub fn only_a_token<'t>(
    unchecked: &Unchecked,
    (call, argument): (Node<'t>, Node<'t>),
    resolved: &Call,
    formal: &Type,
) -> bool {
    let method = &resolved.method;
    let Some(token) = token_variable(formal) else {
        return false;
    };
    let unbounded =
        !method.detail.linked_bounds && method.type_bounds.iter().all(|bound| *bound == Type::class(OBJECT));
    if unwrap(argument).kind() != "class_literal" || !unbounded || rival(unchecked, call, resolved) {
        return false;
    }
    let plain = arguments(call).iter().enumerate().all(|(position, other)| {
        other.id() == argument.id() || plain_argument(unchecked, method, position, unwrap(*other), token)
    });
    let carries = variables(&method.generic_returns).iter().any(|name| name == token);
    plain
        && result_fine(
            unchecked,
            call,
            carries,
            matches!(method.generic_returns, Type::Variable(_)),
        )
}

/// The type parameter `T` of a formal written `Class<T>`.
fn token_variable(formal: &Type) -> Option<&str> {
    match formal {
        Type::Class(name, given) if name == CLASS => match given.as_slice() {
            [Type::Variable(token)] => Some(token),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a type argument is `? extends T`.
fn upper_bound_of(given: &Type, token: &str) -> bool {
    matches!(given, Type::Bounded(false, bound) if **bound == Type::Variable(token.to_string()))
}

/// Whether another argument of the call asks for no conversion whatever `token` is: it holds no raw type of its own,
/// javac does not type it from the call, and its parameter takes `token` bare, as a class token or as an upper bound.
fn plain_argument(unchecked: &Unchecked, method: &Method, position: usize, value: Node, token: &str) -> bool {
    let last = method.generic_parameters.len().saturating_sub(1);
    let Some(parameter) = method.generic_parameters.get(position.min(last)) else {
        return false;
    };
    let mentions = |kind: &Type| variables(kind).iter().any(|name| name == token);
    let open = !mentions(parameter)
        || matches!(parameter, Type::Variable(_))
        || token_variable(parameter) == Some(token)
        || matches!(parameter, Type::Class(_, given)
            if given.iter().all(|given| !mentions(given) || upper_bound_of(given, token)));
    let typed_alone = !matches!(
        value.kind(),
        "lambda_expression" | "method_reference" | "ternary_expression" | "switch_expression"
    );
    open && typed_alone
        && (value.kind() == "class_literal" && token_variable(parameter).is_some()
            || unchecked
                .resolver
                .type_of(value)
                .is_some_and(|kind| unchecked.clean(&kind)))
}
