//! What javac infers for a generic class written without type arguments before `::`. A constructor or static method
//! reference gets its type arguments inferred; an instance method reference takes them from the first parameter of
//! the function type, and stays raw when that type is raw.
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
            let (_, _, method, _) = resolver.reference_method(reference, &parameters)?;
            Some(method.is_static || parameters.first().is_some_and(|first| parameterized(resolver, first, class)))
        });
    !found.unwrap_or(false)
}

/// The method a reference names; nothing for `::new`.
pub fn referenced_name(reference: Node) -> Option<Node> {
    let last = reference.child(u32::try_from(reference.child_count().checked_sub(1)?).ok()?)?;
    (last.kind() == "identifier").then_some(last)
}

fn parameterized(resolver: &Resolver, kind: &Type, class: &str) -> bool {
    match kind {
        Type::Class(name, arguments) if arguments.is_empty() && resolver.index.generic(name) => false,
        Type::Class(name, arguments) if name == class => !arguments.is_empty(),
        _ => resolver
            .index
            .declared_arguments_as(kind, class)
            .is_some_and(|arguments| !arguments.is_empty()),
    }
}
