//! A value of a raw type passed where no unchecked conversion is needed: the parameter takes the raw type as it is,
//! as `Class<T>` takes `List.class` with `T` the raw `List`.
use super::super::super::Unchecked;
use super::super::super::varargs::{arguments, in_scope, variables};
use super::super::{Use, use_of};
use crate::java::types::expr::{Call, unwrap};
use crate::java::types::model::{Method, OBJECT, Type};
use tree_sitter::Node;

const CLASS: &str = "java.lang.Class";

/// Whether a value of `kind` reaches `formal` only through an unchecked conversion, or the engine cannot tell. A type
/// variable in `inferred` takes whatever it meets.
pub fn needs_conversion(unchecked: &Unchecked, formal: &Type, kind: &Type, inferred: &[String]) -> bool {
    let index = unchecked.lint.index;
    match formal {
        Type::Variable(name) => !inferred.contains(name),
        Type::Wildcard => false,
        // `? super C<X>` contains a raw `C`: `C<X>` is a subtype of it with no conversion.
        Type::Bounded(true, bound) if above_raw(unchecked, bound, kind) => false,
        Type::Bounded(_, bound) => needs_conversion(unchecked, bound, kind, inferred),
        Type::Array(element) => match kind {
            Type::Array(given) => needs_conversion(unchecked, element, given, inferred),
            _ => true,
        },
        Type::Class(_, wanted) if wanted.is_empty() => false,
        Type::Class(..) if raw_at_top(unchecked, kind) => true,
        Type::Class(class, wanted) => {
            let given = match kind {
                Type::Class(name, given) if name == class => Some(given.clone()),
                Type::Class(..) => index.declared_arguments_as(kind, class),
                _ => None,
            };
            let Some(given) = given.filter(|given| given.len() == wanted.len()) else {
                return true;
            };
            wanted
                .iter()
                .zip(&given)
                .any(|(wanted, given)| needs_conversion(unchecked, wanted, given, inferred))
        }
        Type::Primitive(_) | Type::Null => true,
    }
}

/// Whether `kind` is a class without type arguments that `bound` extends or is.
fn above_raw(unchecked: &Unchecked, bound: &Type, kind: &Type) -> bool {
    matches!((bound, kind), (Type::Class(from, _), Type::Class(to, given))
        if given.is_empty() && (from == to || unchecked.lint.index.is_subtype(from, to)))
}

/// Whether a value of a raw type can be passed where the method's own type parameters are inferred from it without
/// javac warning: nothing needs a conversion, no other parameter pins those variables inside type arguments where the
/// value is a bare variable, and a result that carries the raw type on is used where that is fine.
pub fn absorbed<'t>(
    unchecked: &Unchecked,
    (call, argument): (Node<'t>, Node<'t>),
    resolved: &Call,
    (formal, kind): (&Type, &Type),
    inferred: &[String],
) -> bool {
    let method = &resolved.method;
    if unseen(unchecked, formal, kind) {
        return true;
    }
    let pinned: Vec<String> = variables(formal)
        .into_iter()
        .filter(|name| inferred.contains(name))
        .collect();
    let mentions = |other: &Type| variables(other).iter().any(|name| pinned.contains(name));
    let free = pinned.iter().all(|name| unbounded_variable(method, name));
    let picked = raw_at_top(unchecked, kind) && rival(unchecked, call, resolved);
    if !free || picked || needs_conversion(unchecked, formal, kind, inferred) {
        return false;
    }
    let passed = arguments(call);
    let others_agree = passed.iter().enumerate().all(|(position, other)| {
        if other.id() == argument.id() {
            return true;
        }
        let last = method.generic_parameters.len().saturating_sub(1);
        let Some(parameter) = method.generic_parameters.get(position.min(last)) else {
            return false;
        };
        if !mentions(parameter) {
            return true;
        }
        if matches!(unwrap(*other).kind(), "lambda_expression" | "method_reference") {
            return false;
        }
        let bare = matches!(parameter, Type::Variable(_))
            || matches!(parameter, Type::Array(element) if matches!(element.as_ref(), Type::Variable(_)));
        bare || matches!(formal, Type::Class(..))
    });
    let carried: Vec<String> = variables(&method.generic_returns)
        .into_iter()
        .filter(|name| inferred.contains(name))
        .collect();
    let followed = carried.iter().all(|name| pinned.contains(name));
    let token = matches!(
        (formal, &method.generic_returns),
        (Type::Class(name, wanted), returns @ Type::Variable(_))
            if name == CLASS && wanted.as_slice() == std::slice::from_ref(returns)
    );
    others_agree && followed && result_fine(unchecked, call, !carried.is_empty(), token)
}

/// Every raw type the value holds meets a wildcard of the parameter, so none of it takes part in inference.
fn unseen(unchecked: &Unchecked, formal: &Type, kind: &Type) -> bool {
    let (Type::Class(wanted_class, wanted), Type::Class(class, given)) = (formal, kind) else {
        return false;
    };
    wanted_class == class
        && wanted.len() == given.len()
        && wanted
            .iter()
            .zip(given)
            .all(|(wanted, given)| matches!(wanted, Type::Wildcard) || !unchecked.holds_raw(given))
}

fn raw_at_top(unchecked: &Unchecked, kind: &Type) -> bool {
    match kind {
        Type::Class(name, arguments) => arguments.is_empty() && unchecked.lint.index.generic(name),
        Type::Array(element) => raw_at_top(unchecked, element),
        _ => false,
    }
}

/// Whether another method of the name takes as many arguments: javac can pick it for a raw value, as
/// `assertThat(Iterable<? extends E>)` over `assertThat(T)`, and then converts the value.
fn rival(unchecked: &Unchecked, call: Node, resolved: &Call) -> bool {
    let method = &resolved.method;
    let count = arguments(call).len();
    unchecked
        .lint
        .index
        .methods(&resolved.declaring, &method.name)
        .iter()
        .any(|(_, other)| {
            other.parameters != method.parameters && (other.parameters.len() == count || other.varargs)
        })
}

fn unbounded_variable(method: &Method, name: &str) -> bool {
    let at = method.type_parameters.iter().position(|own| own == name);
    at.and_then(|at| method.type_bounds.get(at))
        .is_some_and(|bound| *bound == Type::class(OBJECT))
}

/// A result that carries the raw type on must show it, and be used where that is fine. With a `token`, a `Class<T>`
/// parameter of a method that returns `T`, javac fixes `T` to the raw class, so a result used as a parameterized type
/// is converted there.
fn result_fine(unchecked: &Unchecked, call: Node, carries: bool, token: bool) -> bool {
    let created = call.kind() == "object_creation_expression"
        && crate::java::javac::classes::diamond(unchecked.lint.file, call);
    if !created && !carries {
        return true;
    }
    let Some(result) = unchecked.resolver.type_of(call).filter(|result| unchecked.known(result)) else {
        return false;
    };
    let scope = in_scope(unchecked, call);
    if !variables(&result).iter().all(|name| scope.contains(name)) {
        return false;
    }
    if !unchecked.holds_raw(&result) {
        return created;
    }
    match use_of(unchecked, call, &result) {
        Use::Fine => true,
        Use::Converted(at) if token && !matches!(result, Type::Array(_)) => {
            for at in at {
                unchecked.conversion(at);
            }
            true
        }
        _ => false,
    }
}
