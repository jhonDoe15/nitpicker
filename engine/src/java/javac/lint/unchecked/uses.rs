//! Where a value whose type holds a raw type is used. javac converts it without a warning to `Object`, to a raw or
//! reifiable type, and in comparisons, string concatenation, tests and statements; it warns `unchecked conversion`
//! where a raw class type meets a parameterized type it is a subtype of, and takes it as it is where that type has the
//! raw type in the same places (`Class<List>` into `Class<?>`). The engine reports a conversion in a declaration, an
//! assignment, a `return`, an argument (`passed`), the result of a lambda or of a switch rule (`target`) and a
//! `for` over raw elements, and leaves every other use it cannot place to javac.
pub mod passed;
mod target;

use super::values::is_receiver;
use super::{Unchecked, reifiable};
use crate::engine::source::parent;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub enum Use<'t> {
    Fine,
    /// javac converts the value with an unchecked conversion, reported once at each of these nodes.
    Converted(Vec<Node<'t>>),
    Unsure(&'static str),
}

/// How a value of `kind` (which holds a raw type) is used.
pub fn use_of<'t>(unchecked: &Unchecked, node: Node<'t>, kind: &Type) -> Use<'t> {
    let (holder, child, parenthesized) = climbed(node);
    let Some(holder) = holder else {
        return Use::Unsure("a value of a raw type at the top of the file");
    };
    match context(unchecked, node, (holder, child), kind) {
        Use::Converted(_) if parenthesized && holder.kind() == "argument_list" => {
            Use::Unsure("a converted argument in parentheses, which javac reports its own way")
        }
        Use::Converted(_) if holder.kind() == "enhanced_for_statement" => {
            if unwrap(child) == node {
                Use::Converted(vec![child])
            } else {
                Use::Unsure("a loop over a conditional, which javac converts once")
            }
        }
        Use::Converted(mut at) => {
            at.extend(parentheses(node));
            Use::Converted(at)
        }
        found => found,
    }
}

/// The parentheses directly around a value, each of which javac converts again; those around a conditional or a
/// switch already have the type it is converted to.
fn parentheses(node: Node<'_>) -> Vec<Node<'_>> {
    std::iter::successors(parent(node), |holder| parent(*holder))
        .take_while(|holder| holder.kind() == "parenthesized_expression")
        .collect()
}

fn context<'t>(unchecked: &Unchecked, node: Node<'t>, (holder, child): (Node<'t>, Node<'t>), kind: &Type) -> Use<'t> {
    match holder.kind() {
        "expression_statement" if target::switch_of(holder).is_some_and(|switch| !target::discards(switch)) => {
            converted(unchecked, node, kind, target::of(unchecked, holder, child))
        }
        "yield_statement" => converted(unchecked, node, kind, target::of(unchecked, holder, child)),
        "lambda_expression" if holder.child_by_field_name("body") == Some(child) => {
            converted(unchecked, node, kind, target::of(unchecked, holder, child))
        }
        "enhanced_for_statement" => iterated_use(unchecked, holder, kind),
        "expression_statement"
        | "instanceof_expression"
        | "throw_statement"
        | "array_access"
        | "synchronized_statement"
        | "assert_statement" => Use::Fine,
        "binary_expression" => Use::Fine,
        "cast_expression" => Use::Fine,
        "method_invocation" | "field_access" | "method_reference" if is_receiver(child) => {
            receiver_use(unchecked, holder, kind)
        }
        "argument_list" => passed::argument_use(unchecked, holder, (child, node), kind),
        "variable_declarator" if holder.child_by_field_name("value") == Some(child) => {
            declared_use(unchecked, holder, node, kind)
        }
        "assignment_expression" if holder.child_by_field_name("right") == Some(child) => {
            let left = holder.child_by_field_name("left");
            let target = left.and_then(|left| unchecked.resolver.type_of(left));
            converted(unchecked, node, kind, target)
        }
        "assignment_expression" => Use::Fine,
        "return_statement" => converted(unchecked, node, kind, target::of(unchecked, holder, child)),
        _ => Use::Unsure("a value of a raw type used where the engine does not follow it"),
    }
}

/// The node above a value, past parentheses and the branches of `?:`, the child of it the value sits in, and whether
/// parentheses were passed.
fn climbed(node: Node<'_>) -> (Option<Node<'_>>, Node<'_>, bool) {
    let mut child = node;
    let mut parenthesized = false;
    while let Some(holder) = parent(child) {
        let branch = holder.kind() == "ternary_expression" && holder.child_by_field_name("condition") != Some(child);
        if holder.kind() == "parenthesized_expression" || branch {
            parenthesized |= holder.kind() == "parenthesized_expression";
            child = holder;
            continue;
        }
        return (Some(holder), child, parenthesized);
    }
    (None, child, parenthesized)
}

/// The value a `for (X x : value)` iterates: fine when the variable's type is reifiable or `var` and the elements come
/// out of a raw class type as `Object`; raw elements of an array or an `Iterable` are converted to a parameterized
/// variable type, once for the loop.
fn iterated_use<'t>(unchecked: &Unchecked, statement: Node<'t>, kind: &Type) -> Use<'t> {
    let Some(written) = statement.child_by_field_name("type") else {
        return Use::Unsure("a loop variable without a written type");
    };
    let index = unchecked.lint.index;
    let raw = |kind: &Type| matches!(kind, Type::Class(name, arguments) if arguments.is_empty() && index.generic(name));
    let target = unchecked
        .resolver
        .generic_type_node(written)
        .filter(|_| unchecked.lint.file.text_of(written) != "var");
    let plain = unchecked.lint.file.text_of(written) == "var"
        || target
            .as_ref()
            .is_some_and(|target| reifiable(target) && !target.mentions_variable());
    let element = match kind {
        Type::Array(element) => Some(element.as_ref().clone()),
        Type::Class(..) if !raw(kind) => index
            .declared_arguments_as(kind, "java.lang.Iterable")
            .and_then(|arguments| arguments.first().cloned()),
        _ => None,
    };
    if raw(kind) && plain || element.as_ref().is_some_and(|element| raw(element) && plain) {
        return Use::Fine;
    }
    match (element, target.filter(|target| unchecked.known(target))) {
        (Some(element), Some(target)) if raw_conversion(unchecked, &element, &target) => {
            Use::Converted(Vec::new())
        }
        _ => Use::Unsure("the elements of a value of a raw type in a for loop"),
    }
}

/// A `return` of a method, not of a lambda inside it.
fn inside_method(statement: Node) -> bool {
    crate::engine::source::ancestor(statement, &["lambda_expression", "method_declaration", "class_body"])
        .is_some_and(|scope| scope.kind() == "method_declaration")
}

/// A member used on the value: a call through a raw class type is judged where the call is. A field read is fine; a
/// field write through a raw type is checked where the access is.
fn receiver_use<'t>(unchecked: &Unchecked, holder: Node<'t>, kind: &Type) -> Use<'t> {
    if holder.kind() != "method_invocation" {
        return if holder.kind() == "field_access" {
            Use::Fine
        } else {
            Use::Unsure("a method reference through a raw type")
        };
    }
    let raw_top =
        matches!(kind, Type::Class(name, arguments) if arguments.is_empty() && unchecked.lint.index.generic(name));
    if !raw_top {
        return Use::Fine;
    }
    match unchecked.resolver.resolve_call(holder) {
        Some(_) => Use::Fine,
        None => Use::Unsure("a call through a raw type the engine does not resolve"),
    }
}

fn declared_use<'t>(unchecked: &Unchecked, declarator: Node<'t>, value: Node<'t>, kind: &Type) -> Use<'t> {
    let Some(declaration) = parent(declarator) else {
        return Use::Unsure("a declarator outside a declaration");
    };
    let Some(written) = declaration.child_by_field_name("type") else {
        return Use::Unsure("a declaration without a written type");
    };
    if unchecked.lint.file.text_of(written) == "var" {
        return Use::Fine;
    }
    if declarator.child_by_field_name("dimensions").is_some() {
        return Use::Unsure("a declarator with its own array dimensions");
    }
    converted(unchecked, value, kind, unchecked.resolver.generic_type_node(written))
}

/// A value converted to `target`: fine for a reifiable target with no type variable; an unchecked conversion from a
/// raw class type (or array of one) to a parameterized type of a class it extends; anything else goes to javac.
fn converted<'t>(unchecked: &Unchecked, value: Node<'t>, kind: &Type, target: Option<Type>) -> Use<'t> {
    let Some(target) = target.filter(|target| unchecked.known(target)) else {
        return Use::Unsure("a conversion to a type the engine does not know");
    };
    if reifiable(&target) && !target.mentions_variable()
        || value.kind() != "cast_expression" && !passed::needs_conversion(unchecked, &target, kind, &[])
    {
        return Use::Fine;
    }
    if raw_conversion(unchecked, kind, &target) {
        return Use::Converted(vec![value]);
    }
    Use::Unsure("a value of a raw type converted to a type the engine does not judge")
}

/// A raw class type, or an array of one, to a parameterized type of a class it is or extends, with the same array
/// dimensions, whose type arguments are not all `?`.
fn raw_conversion(unchecked: &Unchecked, from: &Type, to: &Type) -> bool {
    let index = unchecked.lint.index;
    match (from, to) {
        (Type::Array(from), Type::Array(to)) => raw_conversion(unchecked, from, to),
        (Type::Class(from, given), Type::Class(to, wanted)) => {
            given.is_empty()
                && index.generic(from)
                && !wanted.is_empty()
                && !reifiable(&Type::Class(to.clone(), wanted.clone()))
                && (from == to || index.is_subtype(from, to))
        }
        _ => false,
    }
}
