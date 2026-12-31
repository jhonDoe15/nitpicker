//! A raw value passed where javac has the type it captured a wildcard to, which the resolver writes as the wildcard.
//! `when(node()).thenReturn(raw)` is such a place for `Node<?> node()`: `T` is `Node<CAP>`, not `Node<?>`.
use super::super::super::Unchecked;
use super::super::super::varargs::arguments;
use crate::java::types::expr::unwrap;
use crate::java::types::model::{Bindings, Type};
use tree_sitter::Node;

/// Whether `formal`, as declared, becomes a type with captured type arguments when `members` is put in.
pub fn captures(unchecked: &Unchecked, call: Node, declaring: &str, formal: &Type, members: &Bindings) -> bool {
    match formal {
        // A type argument that a wildcard receiver fills is always a captured one.
        Type::Class(_, given) => given.iter().any(|argument| match argument {
            Type::Variable(name) => members.get(name).is_some_and(Type::is_wildcard),
            _ => false,
        }),
        Type::Variable(name) => members
            .get(name)
            .is_some_and(|filled| has_wildcard_argument(filled) && taken_from_value(unchecked, call, declaring, name)),
        _ => false,
    }
}

fn has_wildcard_argument(kind: &Type) -> bool {
    matches!(kind, Type::Class(_, given) if given.iter().any(Type::is_wildcard))
}

/// Whether the call is made on the result of a generic method that takes its one type argument from the type of a
/// value, and `variable` is that type argument: javac captures the wildcards of the value's type first, as of every
/// expression. A variable a supertype fills has what the `extends` clause writes.
fn taken_from_value(unchecked: &Unchecked, call: Node, declaring: &str, variable: &str) -> bool {
    let resolver = unchecked.resolver;
    let Some(receiver) = call.child_by_field_name("object").map(unwrap) else {
        return false;
    };
    if receiver.kind() != "method_invocation" || receiver.child_by_field_name("type_arguments").is_some() {
        return false;
    }
    let Some(made) = resolver.resolve_call(receiver) else {
        return false;
    };
    let method = &made.method;
    let Type::Class(returned, given) = &method.generic_returns else {
        return false;
    };
    let listed = unchecked.lint.index.get(returned);
    if returned != declaring
        || !listed.is_some_and(|info| info.type_parameters.iter().any(|(name, _)| name == variable))
    {
        return false;
    }
    let [Type::Variable(own)] = given.as_slice() else {
        return false;
    };
    if !method.type_parameters.contains(own) || method.varargs {
        return false;
    }
    let mentions = |kind: &Type| kind.contains(&|part| matches!(part, Type::Variable(name) if name == own));
    let mut taking = method
        .generic_parameters
        .iter()
        .enumerate()
        .filter(|(_, kind)| mentions(kind));
    let (Some((position, Type::Variable(_))), None) = (taking.next(), taking.next()) else {
        return false;
    };
    arguments(receiver)
        .get(position)
        .and_then(|argument| resolver.type_of(*argument))
        .is_some_and(|kind| has_wildcard_argument(&kind))
}

/// Whether passing `kind` to a captured type is an unchecked conversion: `kind` is a raw type of that class or of one
/// below it.
pub fn converted(unchecked: &Unchecked, kind: &Type, formal: &Type) -> bool {
    let index = unchecked.lint.index;
    matches!((kind, formal), (Type::Class(from, given), Type::Class(to, wanted))
        if given.is_empty() && !wanted.is_empty() && index.generic(from) && (from == to || index.is_subtype(from, to)))
}
