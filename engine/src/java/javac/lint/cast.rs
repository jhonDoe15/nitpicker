//! `cast`: a cast to the very type its operand already has, `redundant cast to String`, at the line of the cast.
//! A cast of a lambda or method reference gives its operand a type, and a type with a wildcard among its own type
//! arguments is captured, so neither is ever redundant. Types are compared as javac prints them: with type variables and type arguments.
use super::Lint;
use super::shown::type_shown;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const CAST: &str = "cast";

pub fn check(lint: &Lint) {
    let mut casts = Vec::new();
    crate::engine::source::walk(lint.file.tree.root_node(), |node| {
        if node.kind() == "cast_expression" {
            casts.push(node);
        }
    });
    if casts.is_empty() {
        return;
    }
    let printing = lint.resolver.printing();
    for cast in casts {
        match redundant(&printing, cast) {
            Some(Some(target)) => lint.report(Lint::line(cast), CAST, format!("redundant cast to {}", type_shown(lint.index, &target))),
            Some(None) => {}
            None => lint.hand_back(&[CAST], cast, "cast or operand type not known"),
        }
    }
}

/// The cast type when the cast is redundant; nothing inside when it is not; nothing at all when it is not known.
fn redundant(resolver: &crate::java::types::scope::Resolver, cast: Node) -> Option<Option<Type>> {
    let mut cursor = cast.walk();
    let types: Vec<Node> = cast.children_by_field_name("type", &mut cursor).collect();
    let [written] = types.as_slice() else { return Some(None) };
    let value = unwrap(cast.child_by_field_name("value")?);
    if matches!(value.kind(), "lambda_expression" | "method_reference") {
        return Some(None);
    }
    let target = resolver.generic_type_node(*written)?;
    if wild(&target) {
        return Some(None);
    }
    let actual = resolver.type_of(value)?;
    if wild(&actual) || actual == Type::Null || unknown(&actual) || unknown(&target) {
        return if unknown(&actual) || unknown(&target) { None } else { Some(None) };
    }
    Some((actual == target).then_some(target))
}

/// Has a wildcard among its own type arguments, which javac captures: `List<?>`, not `List<List<?>>`.
fn wild(kind: &Type) -> bool {
    match kind {
        Type::Class(_, arguments) => arguments.iter().any(|argument| matches!(argument, Type::Wildcard | Type::Bounded(..))),
        _ => false,
    }
}

/// Holds a class the engine could not name.
fn unknown(kind: &Type) -> bool {
    match kind {
        Type::Class(name, arguments) => name == "?" || name.contains('&') || arguments.iter().any(unknown),
        Type::Array(element) => unknown(element),
        _ => false,
    }
}
