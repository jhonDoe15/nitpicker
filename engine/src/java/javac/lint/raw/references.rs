//! What javac infers for a generic class written without type arguments before `::`. A constructor or static method
//! reference gets its type arguments inferred; an instance method reference takes them from the first parameter of
//! the function type, and stays raw when that type is raw.
use super::raw_ancestor;
use crate::engine::source::parent;
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

/// Whether javac may keep the qualifier raw: unless the engine can tell that it does not.
pub fn kept_raw(resolver: &Resolver, reference: Node, class: &str) -> bool {
    if referenced_name(reference).is_none() {
        return false;
    }
    let found = resolver
        .lambda_target(reference)
        .and_then(|target| resolver.function_type(&target))
        .and_then(|(parameters, _)| {
            let name = resolver.file.text_of(referenced_name(reference)?);
            let all_static = resolver
                .index
                .methods(class, name)
                .iter()
                .all(|(_, method)| method.is_static);
            let first = parameters.first();
            Some(all_static || first.is_some_and(|first| parameterized(resolver, first, class)))
        });
    !found.unwrap_or(false) || raw_around(resolver, reference)
}

/// Whether a value in the expression around a reference has a raw type, or one the engine can have wrong: javac can
/// then infer a raw type where the engine reads a parameterized one, as for `Stream.of(typed, raw)`.
pub fn raw_around(resolver: &Resolver, reference: Node) -> bool {
    let mut top = reference;
    while let Some(holder) = parent(top) {
        let kind = holder.kind();
        if kind.ends_with("statement") || kind.ends_with("declarator") || kind.ends_with("body") || kind == "block" {
            break;
        }
        top = holder;
    }
    let mut found = false;
    crate::engine::source::walk(top, |node| {
        let value = matches!(
            node.kind(),
            "identifier" | "field_access" | "method_invocation" | "object_creation_expression" | "cast_expression"
        );
        let around = node.start_byte() > reference.start_byte() || node.end_byte() < reference.end_byte();
        found |= value && around && resolver.type_of(node).is_some_and(|kind| holds_raw(resolver, &kind));
    });
    found
}

fn holds_raw(resolver: &Resolver, kind: &Type) -> bool {
    kind.contains(&|part| resolver.raw(part) || matches!(part, Type::Class(name, _) if raw_ancestor(resolver, name)))
}

/// The method a reference names; nothing for `::new`.
pub fn referenced_name(reference: Node) -> Option<Node> {
    let last = reference.child(u32::try_from(reference.child_count().checked_sub(1)?).ok()?)?;
    (last.kind() == "identifier").then_some(last)
}

fn parameterized(resolver: &Resolver, kind: &Type, class: &str) -> bool {
    match kind {
        Type::Class(name, arguments) if arguments.is_empty() && resolver.index.generic(name) => false,
        Type::Class(name, _) if name != class && raw_ancestor(resolver, name) => false,
        Type::Class(name, arguments) if name == class => !arguments.is_empty(),
        _ => resolver
            .index
            .declared_arguments_as(kind, class)
            .is_some_and(|arguments| !arguments.is_empty()),
    }
}
