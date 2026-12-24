//! A cast to a raw type that javac calls redundant although the code does not compile without it. A `?:`, a `switch`
//! and a call of a method whose result only its target decides (`<T extends List> T load()`) have another type once
//! the cast no longer stands between them and a parameterized target.
use crate::engine::source::{children, parent};
use crate::java::types::expr::{call_arguments, unwrap};
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

/// What the place of a cast expects from the operand once the cast goes.
enum Place {
    /// The cast's type as it is: no target, or one without type arguments.
    Plain,
    /// This type, with type arguments.
    Typed(Type),
    /// A type javac infers together with the operand, or one the engine does not know.
    Open,
}

pub fn needed(resolver: &Resolver, cast: Node, value: Node, target: &Type) -> bool {
    let raw = matches!(target, Type::Class(name, given) if given.is_empty() && resolver.index.generic(name));
    raw && match place(resolver, cast) {
        Place::Plain => false,
        Place::Typed(wanted) => retyped(resolver, value, target, Some(&wanted)),
        Place::Open => retyped(resolver, value, target, None),
    }
}

/// Whether a value has another type than the cast gives it, which the wanted type may not take, once the cast goes.
fn retyped(resolver: &Resolver, value: Node, target: &Type, wanted: Option<&Type>) -> bool {
    match value.kind() {
        "ternary_expression" => ["consequence", "alternative"].iter().filter_map(|field| value.child_by_field_name(field)).map(unwrap).any(|branch| {
            let kind = resolver.type_of(branch);
            let kept = kind.as_ref().is_some_and(|kind| kind == target || *kind == Type::Null || wanted.is_some_and(|wanted| fits(resolver, kind, wanted)));
            !kept || retyped(resolver, branch, target, wanted)
        }),
        "switch_expression" => true,
        "method_invocation" => wanted.is_none() && resolver.resolve_call(value).is_some_and(|call| {
            let decided = |name: &String| call.method.generic_parameters.iter().any(|formal| formal.contains(&|part| *part == Type::Variable(name.clone())));
            matches!(&call.method.generic_returns, Type::Variable(name) if call.method.type_parameters.contains(name) && !decided(name))
        }),
        _ => false,
    }
}

/// Whether a type has the very type arguments a parameterized type wants.
fn fits(resolver: &Resolver, kind: &Type, wanted: &Type) -> bool {
    matches!(wanted, Type::Class(name, given) if resolver.index.declared_arguments_as(kind, name).as_ref() == Some(given))
}

fn place(resolver: &Resolver, cast: Node) -> Place {
    let mut inner = cast;
    let Some(mut holder) = parent(cast) else { return Place::Plain };
    while holder.kind() == "parenthesized_expression" || (holder.kind() == "ternary_expression" && holder.child_by_field_name("condition") != Some(inner)) {
        inner = holder;
        let Some(around) = parent(holder) else { return Place::Plain };
        holder = around;
    }
    match holder.kind() {
        "variable_declarator" if inferred(resolver, holder) => Place::Plain,
        "variable_declarator" => {
            let written = parent(holder).and_then(|declaration| resolver.generic_declared_type(declaration, Some(holder)));
            expecting(written)
        }
        "assignment_expression" | "return_statement" => expecting(resolver.target(inner, true)),
        "argument_list" => match expecting(formal(resolver, holder, inner)) {
            // Without the cast, a call typed by its target may fit more than one overload.
            Place::Typed(_) if unwrap(cast.child_by_field_name("value").unwrap_or(cast)).kind() == "method_invocation" => Place::Open,
            found => found,
        },
        "lambda_expression" | "yield_statement" | "array_initializer" => Place::Open,
        "expression_statement" if parent(holder).is_some_and(|rule| rule.kind() == "switch_rule") => Place::Open,
        _ => Place::Plain,
    }
}

fn expecting(kind: Option<Type>) -> Place {
    match kind {
        Some(Type::Class(_, given)) if given.is_empty() => Place::Plain,
        Some(kind @ Type::Class(..)) if !kind.mentions_variable() => Place::Typed(kind),
        _ => Place::Open,
    }
}

fn inferred(resolver: &Resolver, declarator: Node) -> bool {
    let written = parent(declarator).and_then(|declaration| declaration.child_by_field_name("type"));
    written.is_some_and(|written| resolver.inferred_local(resolver.file.text_of(written)))
}

/// The parameter an argument goes to, as the method declares it.
fn formal(resolver: &Resolver, list: Node, argument: Node) -> Option<Type> {
    let call = parent(list)?;
    let position = call_arguments(call).iter().position(|given| *given == argument)?;
    let resolved = match call.kind() {
        "method_invocation" => resolver.resolve_call(call)?,
        "object_creation_expression" if !children(call).iter().any(|part| part.kind() == "class_body") => resolver.resolve_constructor(call)?,
        _ => return None,
    };
    resolved.method.generic_parameters.get(position).cloned()
}
