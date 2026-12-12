//! The type arguments javac infers for a generic method or constructor call, in the cases the engine can be sure of:
//! each type variable is matched against the written types of the arguments, and a diamond takes the type the
//! place asks for. Anything else is left unknown, and the check is handed back.
use super::super::super::Context;
use super::super::written::{Argument, Written, written};
use crate::engine::source::named_children;
use crate::java::types::model::{Method, Type};
use std::collections::HashMap;
use tree_sitter::Node;

const BOXES: &[(&str, &str)] = &[
    ("int", "java.lang.Integer"), ("long", "java.lang.Long"), ("short", "java.lang.Short"), ("byte", "java.lang.Byte"),
    ("char", "java.lang.Character"), ("boolean", "java.lang.Boolean"), ("float", "java.lang.Float"), ("double", "java.lang.Double"),
];

fn class(name: &str) -> Written {
    Written::Class(name.to_string(), None, name.to_string())
}

/// The written type of an argument, when the engine knows it exactly.
fn argument_type(context: &Context, argument: Node) -> Option<Written> {
    let argument = crate::java::types::expr::unwrap(argument);
    match argument.kind() {
        "identifier" => super::closed::variable_type(context, argument).or_else(|| field_type(context, argument)),
        "string_literal" | "text_block" => Some(class("java.lang.String")),
        "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => {
            let long = context.text(argument).ends_with(['l', 'L']);
            Some(class(if long { "java.lang.Long" } else { "java.lang.Integer" }))
        }
        "true" | "false" => Some(class("java.lang.Boolean")),
        "class_literal" => {
            let kind = written(context, argument.named_child(0)?)?;
            let boxed = match &kind {
                Written::Primitive(name) => class(BOXES.iter().find(|(primitive, _)| primitive == name)?.1),
                Written::Class(..) => kind,
                _ => return None,
            };
            let shown = format!("java.lang.Class<{}>", super::super::written::text(&boxed));
            Some(Written::Class("java.lang.Class".to_string(), Some(vec![Argument::Is(boxed)]), shown))
        }
        "object_creation_expression" => {
            let kind = argument.child_by_field_name("type")?;
            let has_body = crate::engine::source::children(argument).iter().any(|part| part.kind() == "class_body");
            if has_body || super::uses::diamond(kind) {
                return None;
            }
            written(context, kind)
        }
        "method_invocation" => returned(context, argument),
        _ => None,
    }
}

/// The result type of a call whose method's result is a class without type variables, or one of the method's own
/// type variables that its arguments decide.
fn returned(context: &Context, call: Node) -> Option<Written> {
    let found = context.resolver.resolve_call(call)?;
    let method = &found.method;
    match &method.generic_returns {
        Type::Variable(name) if method.type_parameters.contains(name) => call_arguments(context, method, call)?.remove(name),
        Type::Class(name, given) if given.is_empty() => Some(class(name)),
        _ => None,
    }
}

/// The written type of a field read by its simple name.
fn field_type(context: &Context, usage: Node) -> Option<Written> {
    let Some(crate::java::types::expr::Binding::Field(_, info, field)) = context.resolver.binding(usage, context.text(usage)) else { return None };
    Some(super::super::written::from_type(context, &field.generic, &info.name))
}

fn boxed(kind: Written) -> Written {
    match kind {
        Written::Primitive(name) => BOXES.iter().find(|(primitive, _)| *primitive == name).map_or(Written::Primitive(name), |(_, wrapper)| class(wrapper)),
        other => other,
    }
}

/// Matches a formal type against the type of an argument, binding the method's type variables.
fn unify(context: &Context, formal: &Type, actual: &Written, own: &[String], bound: &mut HashMap<String, Written>) -> bool {
    match formal {
        Type::Variable(name) if own.contains(name) => {
            let actual = boxed(actual.clone());
            if matches!(actual, Written::Primitive(_)) {
                return false;
            }
            match bound.get(name) {
                Some(known) => super::super::written::text(known) == super::super::written::text(&actual),
                None => {
                    bound.insert(name.clone(), actual);
                    true
                }
            }
        }
        Type::Class(name, given) if mentions(formal, own) => {
            let Written::Class(actual_name, actual_given, _) = actual else { return false };
            if actual_name != name {
                return lift(context, actual, name, 0).is_some_and(|lifted| unify(context, formal, &lifted, own, bound));
            }
            let Some(actual_given) = actual_given else { return false };
            given.len() == actual_given.len()
                && given.iter().zip(actual_given).all(|(part, argument)| match (part, argument) {
                    (Type::Bounded(_, inner), Argument::Is(kind) | Argument::Extends(kind)) => unify(context, inner, kind, own, bound),
                    (Type::Bounded(..) | Type::Wildcard, _) => !mentions(part, own),
                    (other, Argument::Is(kind)) => unify(context, other, kind, own, bound),
                    (other, _) => !mentions(other, own),
                })
        }
        Type::Array(element) if mentions(formal, own) => match actual {
            Written::Array(inner) if !matches!(**inner, Written::Primitive(_)) => unify(context, element, inner, own, bound),
            _ => false,
        },
        _ => true,
    }
}

/// The supertype `target` of a parameterized class type, as javac's `asSuper` gives it: the class's type arguments put
/// in for its type parameters along the `extends` and `implements` clauses. `None` for a raw or wildcard-parameterized
/// type (javac converts or captures those) or a class the index does not know up to `target`.
fn lift(context: &Context, actual: &Written, target: &str, depth: usize) -> Option<Written> {
    let Written::Class(name, given, _) = actual else { return None };
    let info = context.resolver.index.get(name)?;
    if depth > 32 || info.type_parameters.len() != given.as_ref().map_or(0, Vec::len) {
        return None;
    }
    let mut map = HashMap::new();
    for ((parameter, _), argument) in info.type_parameters.iter().zip(given.iter().flatten()) {
        let Argument::Is(kind) = argument else { return None };
        map.insert(parameter.clone(), kind.clone());
    }
    let supers = if info.bounded_supers.is_empty() { &info.generic_supers } else { &info.bounded_supers };
    let lifted: Vec<Written> = supers.iter().map(|kind| put_in(context, kind, &map)).collect::<Option<_>>()?;
    if let Some(found) = lifted.iter().find(|kind| matches!(kind, Written::Class(class, _, _) if class == target)) {
        return Some(found.clone());
    }
    lifted.iter().find_map(|kind| lift(context, kind, target, depth + 1))
}

/// Whether a class is nested in a generic class: javac prints an inner class with its outer type's arguments, which
/// the index does not keep.
fn generic_outer(context: &Context, name: &str) -> bool {
    let index = context.resolver.index;
    let mut current = name;
    while let Some((outer, _)) = current.rsplit_once(['.', '$']) {
        if index.get(outer).is_some_and(|info| !info.type_parameters.is_empty()) {
            return true;
        }
        current = outer;
    }
    false
}

/// A supertype from the index with the class's type parameters replaced by what the subtype gives them.
fn put_in(context: &Context, kind: &Type, map: &HashMap<String, Written>) -> Option<Written> {
    match kind {
        Type::Variable(name) => map.get(name).cloned(),
        Type::Primitive(name) => Some(Written::Primitive((*name).to_string())),
        Type::Array(element) => Some(Written::Array(Box::new(put_in(context, element, map)?))),
        Type::Class(name, given) => {
            if generic_outer(context, name) {
                return None;
            }
            let generic = context.resolver.index.get(name).is_some_and(|info| !info.type_parameters.is_empty());
            if given.is_empty() {
                return (!generic).then(|| class(name));
            }
            let arguments: Vec<Argument> = given
                .iter()
                .map(|part| match part {
                    Type::Wildcard => Some(Argument::Open("?".to_string())),
                    Type::Bounded(true, inner) => Some(Argument::Open(format!("? super {}", super::super::written::text(&put_in(context, inner, map)?)))),
                    Type::Bounded(false, inner) => put_in(context, inner, map).map(Argument::Extends),
                    other => put_in(context, other, map).map(Argument::Is),
                })
                .collect::<Option<_>>()?;
            let print = super::super::written::shown(name, Some(&arguments));
            Some(Written::Class(name.clone(), Some(arguments), print))
        }
        _ => None,
    }
}

fn mentions(kind: &Type, own: &[String]) -> bool {
    match kind {
        Type::Variable(name) => own.contains(name),
        Type::Class(_, given) => given.iter().any(|part| mentions(part, own)),
        Type::Array(element) | Type::Bounded(_, element) => mentions(element, own),
        _ => false,
    }
}

/// What each type variable of the method stands for at the call, from its explicit type arguments or its arguments.
pub fn call_arguments(context: &Context, method: &Method, call: Node) -> Option<HashMap<String, Written>> {
    if let Some(list) = call.child_by_field_name("type_arguments") {
        let given: Vec<Node> = named_children(list).into_iter().filter(|part| !part.kind().ends_with("comment")).collect();
        let found: Option<Vec<Written>> = given.iter().map(|part| written(context, *part)).collect();
        return Some(method.type_parameters.iter().cloned().zip(found?).collect());
    }
    bind(context, method, &method.type_parameters, call)
}

/// Binds the variables `own` by matching the method's formal types against its arguments at the call.
fn bind(context: &Context, method: &Method, own: &[String], call: Node) -> Option<HashMap<String, Written>> {
    let arguments: Vec<Node> = named_children(call.child_by_field_name("arguments")?).into_iter().filter(|part| !part.kind().ends_with("comment")).collect();
    if arguments.len() != method.generic_parameters.len() {
        return None;
    }
    let mut bound = HashMap::new();
    for (formal, argument) in method.generic_parameters.iter().zip(&arguments) {
        if !mentions(formal, own) {
            continue;
        }
        let actual = argument_type(context, *argument)?;
        if !unify(context, formal, &actual, own, &mut bound) {
            return None;
        }
    }
    Some(bound)
}

/// What the place of a diamond asks for: the type arguments of the same class, nothing, or something the engine
/// cannot tell.
enum Target {
    Same(Vec<Argument>),
    Free,
    Unknown,
}

/// The type the place of a diamond writes for it: the result type of the method it is returned from, or the
/// declared type of the variable it initializes; a statement of its own asks for nothing.
fn target(context: &Context, expression: Node, class: &str) -> Target {
    let mut inner = expression;
    let Some(mut holder) = crate::engine::source::parent(expression) else { return Target::Unknown };
    while holder.kind() == "parenthesized_expression" {
        inner = holder;
        let Some(above) = crate::engine::source::parent(holder) else { return Target::Unknown };
        holder = above;
    }
    let written_type = match holder.kind() {
        "expression_statement" => return Target::Free,
        "return_statement" => {
            let method = crate::engine::source::ancestor(holder, &["lambda_expression", "method_declaration", "class_body"]);
            method.filter(|method| method.kind() == "method_declaration" && method.child_by_field_name("dimensions").is_none()).and_then(|method| method.child_by_field_name("type"))
        }
        "variable_declarator" if holder.child_by_field_name("value") == Some(inner) && holder.child_by_field_name("dimensions").is_none() => {
            crate::engine::source::parent(holder).and_then(|declaration| declaration.child_by_field_name("type")).filter(|kind| context.text(*kind) != "var")
        }
        _ => None,
    };
    match written_type.and_then(|kind| written(context, kind)) {
        Some(Written::Class(name, Some(given), _)) if name == class && given.iter().all(|part| matches!(part, Argument::Is(_))) => Target::Same(given),
        Some(Written::Class(name, None, _)) if context.resolver.index.get(&name).is_some_and(|info| info.type_parameters.is_empty()) => Target::Free,
        _ => Target::Unknown,
    }
}

/// The type arguments of `new C<>(...)`: those of the type the place asks for when it is the same class, or, when
/// the place asks for nothing, those the constructor's arguments decide.
pub fn diamond_arguments(context: &Context, creation: Node, class: &str) -> Option<Vec<Argument>> {
    match target(context, creation, class) {
        Target::Same(given) => Some(given),
        Target::Unknown => None,
        Target::Free => {
            let info = context.resolver.index.get(class)?;
            let own: Vec<String> = info.type_parameters.iter().map(|(name, _)| name.clone()).collect();
            let constructor = context.resolver.resolve_constructor(creation)?;
            if constructor.method.type_parameters.iter().any(|name| !own.contains(name)) {
                return None;
            }
            let mut bound = bind(context, &constructor.method, &own, creation)?;
            own.iter().map(|name| bound.remove(name).map(Argument::Is)).collect()
        }
    }
}
