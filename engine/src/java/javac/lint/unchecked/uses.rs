//! Where a value whose type holds a raw type is used. javac converts it without a warning to `Object`, to a raw or
//! reifiable type, and in comparisons, string concatenation, tests and statements; it warns `unchecked conversion`
//! where a raw class type meets a parameterized type it is a subtype of. The engine reports that in a declaration, an
//! assignment and a `return`, and leaves every other use it cannot place to javac.
use super::values::{is_receiver, unchecked_member};
use super::{Unchecked, reifiable};
use crate::engine::source::{named_children, parent};
use crate::java::types::model::Type;
use tree_sitter::Node;

pub enum Use<'t> {
    Fine,
    /// javac converts the value with an unchecked conversion, reported at this node.
    Converted(Node<'t>),
    Unsure(&'static str),
}

/// How a value of `kind` (which holds a raw type) is used.
pub fn use_of<'t>(unchecked: &Unchecked, node: Node<'t>, kind: &Type) -> Use<'t> {
    let (holder, child, parenthesized) = climbed(node);
    let Some(holder) = holder else { return Use::Unsure("a value of a raw type at the top of the file") };
    match context(unchecked, node, (holder, child), kind) {
        Use::Converted(_) if parenthesized => Use::Unsure("a converted value in parentheses, which javac reports once per pair"),
        found => found,
    }
}

fn context<'t>(unchecked: &Unchecked, node: Node<'t>, (holder, child): (Node<'t>, Node<'t>), kind: &Type) -> Use<'t> {
    match holder.kind() {
        "expression_statement" if parent(holder).is_some_and(|rule| rule.kind() == "switch_rule") => Use::Unsure("the value of a switch rule"),
        "enhanced_for_statement" => iterated_use(unchecked, holder, kind),
        "expression_statement" | "instanceof_expression" | "throw_statement" | "array_access" | "synchronized_statement" | "assert_statement" => Use::Fine,
        "binary_expression" => Use::Fine,
        "cast_expression" => Use::Fine,
        "method_invocation" | "field_access" | "method_reference" if is_receiver(child) => receiver_use(unchecked, holder, kind),
        "argument_list" => argument_use(unchecked, holder, child),
        "variable_declarator" if holder.child_by_field_name("value") == Some(child) => declared_use(unchecked, holder, node, kind),
        "assignment_expression" if holder.child_by_field_name("right") == Some(child) => {
            let left = holder.child_by_field_name("left");
            let target = left.and_then(|left| unchecked.resolver.type_of(left));
            converted(unchecked, node, kind, target)
        }
        "assignment_expression" => Use::Fine,
        "return_statement" => {
            let target = unchecked.resolver.returned_type(holder).filter(|_| inside_method(holder));
            converted(unchecked, node, kind, target)
        }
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

/// The value a `for (X x : value)` iterates: fine when the variable's type is reifiable and the elements come out of
/// a raw class type as `Object`; an array of raw types converts each element, which goes to javac.
fn iterated_use<'t>(unchecked: &Unchecked, statement: Node<'t>, kind: &Type) -> Use<'t> {
    let Some(written) = statement.child_by_field_name("type") else { return Use::Unsure("a loop variable without a written type") };
    let raw_top = matches!(kind, Type::Class(name, arguments) if arguments.is_empty() && unchecked.lint.index.generic(name));
    let plain = unchecked.lint.file.text_of(written) == "var"
        || unchecked.resolver.generic_type_node(written).is_some_and(|target| reifiable(&target) && !target.mentions_variable());
    if raw_top && plain { Use::Fine } else { Use::Unsure("the elements of a value of a raw type in a for loop") }
}

/// A `return` of a method, not of a lambda inside it.
fn inside_method(statement: Node) -> bool {
    crate::engine::source::ancestor(statement, &["lambda_expression", "method_declaration", "class_body"]).is_some_and(|scope| scope.kind() == "method_declaration")
}

/// A member used on the value: an unchecked call when the value is a raw class type and the member's parameter types
/// are not their erasure. A field read is fine; a field write through a raw type is checked where the access is.
fn receiver_use<'t>(unchecked: &Unchecked, holder: Node<'t>, kind: &Type) -> Use<'t> {
    if holder.kind() != "method_invocation" {
        return if holder.kind() == "field_access" { Use::Fine } else { Use::Unsure("a method reference through a raw type") };
    }
    let raw_top = matches!(kind, Type::Class(name, arguments) if arguments.is_empty() && unchecked.lint.index.generic(name));
    if !raw_top {
        return Use::Fine;
    }
    match unchecked.resolver.resolve_call(holder) {
        Some(call) if !unchecked_member(&call.method) => Use::Fine,
        Some(_) => Use::Unsure("an unchecked call of a member of a raw type"),
        None => Use::Unsure("a call through a raw type the engine does not resolve"),
    }
}

/// An argument: fine where the parameter is a type without type arguments that the call does not infer.
fn argument_use<'t>(unchecked: &Unchecked, list: Node<'t>, argument: Node<'t>) -> Use<'t> {
    let Some(call) = parent(list) else { return Use::Unsure("an argument outside a call") };
    let resolver = unchecked.resolver;
    let resolved = match call.kind() {
        "method_invocation" => resolver.resolve_call(call),
        "object_creation_expression" => resolver.resolve_constructor(call),
        "explicit_constructor_invocation" => resolver.resolve_delegation(call),
        _ => None,
    };
    let Some(resolved) = resolved else { return Use::Unsure("an argument of a call the engine does not resolve") };
    let position = named_children(list).iter().filter(|part| !part.kind().ends_with("comment")).position(|part| part.id() == argument.id()).unwrap_or(0);
    let formals = &resolved.method.generic_parameters;
    let formal = match formals.get(position) {
        Some(Type::Array(element)) if resolved.method.varargs && position + 1 == formals.len() => {
            if matches!(unchecked.resolver.type_of(argument), Some(Type::Array(_))) { formals.get(position) } else { Some(element.as_ref()) }
        }
        Some(found) => Some(found),
        None if resolved.method.varargs => match formals.last() {
            Some(Type::Array(element)) => Some(element.as_ref()),
            _ => None,
        },
        None => None,
    };
    match formal {
        Some(formal) if !formal.mentions_variable() && reifiable(formal) => Use::Fine,
        _ => Use::Unsure("a value of a raw type passed where the parameter has type arguments or is inferred"),
    }
}

fn declared_use<'t>(unchecked: &Unchecked, declarator: Node<'t>, value: Node<'t>, kind: &Type) -> Use<'t> {
    let Some(declaration) = parent(declarator) else { return Use::Unsure("a declarator outside a declaration") };
    let Some(written) = declaration.child_by_field_name("type") else { return Use::Unsure("a declaration without a written type") };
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
    let Some(target) = target.filter(|target| unchecked.known(target)) else { return Use::Unsure("a conversion to a type the engine does not know") };
    if reifiable(&target) && !target.mentions_variable() {
        return Use::Fine;
    }
    if raw_conversion(unchecked, kind, &target) {
        return Use::Converted(value);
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
            given.is_empty() && index.generic(from) && !wanted.is_empty() && !reifiable(&Type::Class(to.clone(), wanted.clone())) && (from == to || index.is_subtype(from, to))
        }
        _ => false,
    }
}
