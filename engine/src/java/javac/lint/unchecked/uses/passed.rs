//! Calls that javac calls unchecked: of a member of a raw type, whose parameter types are not their own erasure, and
//! of a method that takes a value of a raw type where its parameter has type arguments.
mod absorbed;
mod captured;
mod tokens;

use super::super::super::shown::{annotated_parameters, class_shown, method_shown};
use super::super::varargs::arguments;
use super::super::{UNCHECKED, Unchecked, reifiable};
use super::{Use, raw_conversion};
use crate::engine::source::{children, parent};
use crate::java::types::expr::{Call, unwrap};
use crate::java::types::model::{Method, MethodParts, Type, flag};
use tree_sitter::Node;

pub use absorbed::needs_conversion;

/// A member whose parameter types are not their own erasure: javac warns when it is called through a raw type.
fn unchecked_member(method: &Method) -> bool {
    !method.is_static
        && method
            .generic_parameters
            .iter()
            .zip(&method.parameters)
            .any(|(generic, erased)| generic != erased)
}

/// Reports the call of a member through a raw type, when javac does; the reason why the engine cannot tell, if so.
pub fn raw_call(unchecked: &Unchecked, node: Node, call: &Call) -> Option<&'static str> {
    if !unchecked_member(&call.method) {
        return None;
    }
    if children(node).iter().any(|part| part.kind() == "class_body") {
        return Some("an anonymous class of a raw type, whose constructor javac calls unchecked");
    }
    if arguments(node)
        .into_iter()
        .any(|argument| matches!(unwrap(argument).kind(), "lambda_expression" | "method_reference"))
    {
        return Some("a lambda or method reference passed to a member of a raw type");
    }
    let index = unchecked.lint.index;
    let method = Method::from(MethodParts {
        type_parameters: own_parameters(unchecked, node, call),
        ..call.method.clone().into_parts()
    });
    if annotated_parameters(index, &call.declaring, &call.method) {
        return Some("a member of a raw type whose parameter types javac prints with their annotations");
    }
    let Some(member) = method_shown(index, &call.declaring, &method, &[]) else {
        return Some("a member of a raw type whose signature the engine does not know");
    };
    let line = super::super::casts::line_at(node);
    unchecked.lint.report(
        line,
        UNCHECKED,
        format!(
            "unchecked call to {member} as a member of the raw type {}",
            class_shown(index, &call.declaring)
        ),
    );
    None
}

/// An argument whose type holds a raw type: fine in a call through a raw type, where the parameter is a type without
/// type arguments, and where it is a type variable that takes the raw type without a conversion.
pub fn argument_use<'t>(
    unchecked: &Unchecked,
    list: Node<'t>,
    (argument, value): (Node<'t>, Node<'t>),
    kind: &Type,
) -> Use<'t> {
    let Some(call) = parent(list) else {
        return Use::Unsure("an argument outside a call");
    };
    let Some(resolved) = called(unchecked, call) else {
        return Use::Unsure("an argument of a call the engine does not resolve");
    };
    let method = &resolved.method;
    if (resolved.raw || super::super::values::created_raw(unchecked, call)) && !method.is_static {
        return Use::Fine;
    }
    let position = arguments(call)
        .iter()
        .position(|part| part.id() == argument.id())
        .unwrap_or(0);
    let Some(formal) = formal(unchecked, method, position, argument) else {
        return Use::Unsure("an argument without a parameter");
    };
    let inferred = own_parameters(unchecked, call, &resolved);
    let own = |part: &Type| matches!(part, Type::Variable(name) if inferred.contains(name));
    if formal.contains(&own) {
        if call.child_by_field_name("type_arguments").is_some() {
            return Use::Unsure("a value of a raw type passed to a call with explicit type arguments");
        }
        let taken = alone(method, &own) && free_variable(method, formal);
        return if taken
            || tokens::only_a_token(unchecked, (call, argument), &resolved, formal)
            || absorbed::absorbed(unchecked, (call, argument), &resolved, (formal, kind), &inferred)
        {
            Use::Fine
        } else {
            Use::Unsure("a value of a raw type passed where the parameter is inferred")
        };
    }
    if !formal.mentions_variable() && reifiable(formal) {
        return Use::Fine;
    }
    if value.id() != argument.id() {
        return Use::Unsure(
            "a branch of a conditional or a value in parentheses passed where the parameter has type arguments",
        );
    }
    let receiver = unchecked.resolver.captured(&resolved.receiver);
    let members = unchecked.lint.index.declared_map(&receiver, &resolved.declaring);
    let captured = !method.is_static && captured::captures(unchecked, call, &resolved.declaring, formal, &members);
    let formal = formal.substitute(&members);
    let lost = captured && captured::converted(unchecked, kind, &formal);
    if lost && method.varargs {
        return Use::Unsure("a value of a raw type passed where varargs take a captured type");
    }
    if !lost && unchecked.known(&formal) && !absorbed::needs_conversion(unchecked, &formal, kind, &[]) {
        return Use::Fine;
    }
    if !unchecked.known(&formal) || !(lost || raw_conversion(unchecked, kind, &formal)) {
        return Use::Unsure("a value of a raw type passed where the parameter has type arguments");
    }
    if erases_result(unchecked, call, method) {
        return Use::Unsure("an unchecked call whose result javac erases");
    }
    applied(unchecked, call, &resolved);
    Use::Converted(vec![value])
}

fn called(unchecked: &Unchecked, call: Node) -> Option<Call> {
    let resolver = unchecked.resolver;
    match call.kind() {
        "method_invocation" => resolver.resolve_call(call),
        "object_creation_expression" => resolver.resolve_constructor(call),
        "explicit_constructor_invocation" => resolver.resolve_delegation(call),
        _ => None,
    }
}

/// Whether only one parameter, and not the result, mentions the method's own type parameters.
fn alone(method: &Method, own: &dyn Fn(&Type) -> bool) -> bool {
    let mentions = method.generic_parameters.iter().filter(|other| other.contains(&own));
    mentions.count() == 1 && !method.generic_returns.contains(&own)
}

/// The type parameters of the method itself: a resolved constructor can list those of its class after its own, which
/// only a diamond infers.
fn own_parameters(unchecked: &Unchecked, node: Node, call: &Call) -> Vec<String> {
    let method = &call.method;
    if method.name != "<init>" || crate::java::javac::classes::diamond(unchecked.lint.file, node) {
        return method.type_parameters.clone();
    }
    let class = unchecked
        .lint
        .index
        .get(&call.declaring)
        .map_or_default(|info| info.type_parameters.iter().map(|(name, _)| name).collect::<Vec<_>>());
    let own = method.type_parameters.len().saturating_sub(class.len());
    let listed = method.type_parameters[own..].iter().eq(class);
    method.type_parameters[..if listed { own } else { method.type_parameters.len() }].to_vec()
}

/// The parameter type an argument is passed to: the element of a varargs parameter in a call that spells its elements.
fn formal<'m>(unchecked: &Unchecked, method: &'m Method, position: usize, argument: Node) -> Option<&'m Type> {
    let formals = &method.generic_parameters;
    let last = formals.len().checked_sub(1)?;
    match formals.get(position.min(last))? {
        Type::Array(element) if method.varargs && position >= last => {
            let whole = position == last && matches!(unchecked.resolver.type_of(argument), Some(Type::Array(_)));
            if whole { formals.get(last) } else { Some(element) }
        }
        found => (position <= last).then_some(found),
    }
}

/// A type variable of the method itself that any class fits.
fn free_variable(method: &Method, formal: &Type) -> bool {
    let Type::Variable(name) = formal else { return false };
    let at = method.type_parameters.iter().position(|own| own == name);
    at.and_then(|at| method.type_bounds.get(at))
        .is_some_and(|bound| *bound == Type::class(crate::java::types::model::OBJECT))
}

/// Whether the erasure of the result of an unchecked call can be seen: the call is a value, of a type that is not its
/// own erasure, or a class whose type arguments a diamond infers.
fn erases_result(unchecked: &Unchecked, call: Node, method: &Method) -> bool {
    match call.kind() {
        "method_invocation" => {
            let statement = parent(call)
                .filter(|holder| holder.kind() == "expression_statement")
                .and_then(parent);
            statement.is_none_or(|holder| holder.kind() == "switch_rule") && method.generic_returns != method.returns
        }
        "object_creation_expression" => {
            crate::java::javac::classes::diamond(unchecked.lint.file, call)
                || children(call).iter().any(|part| part.kind() == "class_body")
        }
        _ => false,
    }
}

/// Reports, once for each call, that an argument needs an unchecked conversion.
fn applied(unchecked: &Unchecked, node: Node, call: &Call) {
    if !unchecked.applied.borrow_mut().insert(node.id()) {
        return;
    }
    let index = unchecked.lint.index;
    let kind = index.get(&call.declaring).map_or("class", |info| match info.flags {
        _ if info.is_interface => "interface",
        flags if flags & flag::ENUM != 0 => "enum",
        flags if flags & flag::RECORD != 0 => "record",
        _ => "class",
    });
    let what = if call.method.name == "<init>" {
        "constructor"
    } else {
        "method"
    };
    let shown = class_shown(index, &call.declaring);
    let line = super::super::casts::line_at(node);
    unchecked.lint.report(
        line,
        UNCHECKED,
        format!(
            "unchecked method invocation: {what} {} in {kind} {shown} is applied to given types",
            call.method.name
        ),
    );
}
