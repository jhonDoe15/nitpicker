//! What `ImmutableChecker` asks about a class besides its fields: the nearest `@Immutable` supertype, the
//! `containerOf` type parameters in scope, whether it is local, and the names javac prints for it.
use super::super::super::Context;
use super::super::super::hierarchy::closure;
use super::super::safety::{annotated, any_marked, marker};
use super::super::written::{from_type, text};
use crate::engine::source::parent;
use crate::java::types::model::{ClassInfo, Type, flag};
use tree_sitter::Node;

/// `immutableSupertype`: the first type of the closure, the class itself left out, that carries `@Immutable`
/// (inherited through superclasses), seen through the type arguments of the class.
pub fn immutable_supertype(context: &Context, class: &str) -> Option<Type> {
    let index = context.resolver.index;
    let info = index.get(class)?;
    if !any_marked(context, class) {
        return None;
    }
    let above = closure(index, class)
        .into_iter()
        .find(|above| annotated(context, above))?;
    let own = Type::Class(
        info.name.clone(),
        info.type_parameters
            .iter()
            .map(|(name, _)| Type::Variable(name.clone()))
            .collect(),
    );
    let given = index.arguments_as(&own, &above).unwrap_or_default();
    Some(Type::Class(above, given))
}

/// Whether the written type of an anonymous class gives a type variable or a wildcard anywhere: the engine's model
/// of the anonymous class reads those as their erasure.
pub fn unsure_arguments(context: &Context, kind: Node) -> bool {
    let mut pending = vec![kind];
    while let Some(part) = pending.pop() {
        match part.kind() {
            "wildcard" => return true,
            "type_identifier"
                if matches!(
                    super::super::written::written(context, part),
                    Some(super::super::written::Written::Variable(..)) | None
                ) =>
            {
                return true;
            }
            _ => pending.extend(crate::engine::source::named_children(part)),
        }
    }
    false
}

/// `typeOrSuperHasImmutableAnnotation`.
pub fn type_or_super_immutable(context: &Context, class: &str) -> bool {
    annotated(context, class) || immutable_supertype(context, class).is_some()
}

/// The text javac prints for a type read as the class `scope` sees it.
pub fn shown(context: &Context, kind: &Type, scope: &str) -> String {
    javac_name(&text(&from_type(context, kind, scope)))
}

/// javac's full name of a class: a local class starts its own (`Outer.1Local.Inner` is `Local.Inner`).
pub fn javac_name(name: &str) -> String {
    let parts: Vec<&str> = name.split('.').collect();
    let Some(at) = parts
        .iter()
        .rposition(|part| part.starts_with(|first: char| first.is_ascii_digit()))
    else {
        return name.to_string();
    };
    let mut kept = vec![parts[at].trim_start_matches(|digit: char| digit.is_ascii_digit())];
    kept.extend(&parts[at + 1..]);
    kept.join(".")
}

/// `isStatic` of a class symbol: declared `static`, or a nested interface, enum, record or annotation, or a member of
/// an interface.
fn static_class(context: &Context, info: &ClassInfo) -> bool {
    if info.flags & flag::STATIC != 0 {
        return true;
    }
    let Some((outer, last)) = info.name.rsplit_once('.') else {
        return false;
    };
    let Some(holder) = context.resolver.index.get(outer) else {
        return false;
    };
    let local = last.starts_with(|first: char| first.is_ascii_digit());
    let implicit = info.is_interface || info.flags & (flag::ENUM | flag::RECORD | flag::ANNOTATION) != 0;
    implicit || (!local && holder.is_interface)
}

/// `immutableTypeParametersInScope`: from the class outwards, the type parameters each `@Immutable` class names in
/// its `containerOf`, until a static class that carries one.
pub fn container_parameters(context: &Context, start: &str) -> Vec<String> {
    let index = context.resolver.index;
    let mut found: Vec<String> = Vec::new();
    let mut current = Some(start.to_string());
    while let Some(name) = current {
        let Some(info) = index.get(&name) else { break };
        if let Some(held) = marker(context, &name) {
            let parameters = info.type_parameters.iter().map(|(parameter, _)| parameter);
            for parameter in parameters.filter(|parameter| held.container_of.contains(parameter)) {
                if !found.contains(parameter) {
                    found.push(parameter.clone());
                }
            }
            if static_class(context, info) {
                break;
            }
        }
        current = name
            .rsplit_once('.')
            .map(|(outer, _)| outer.to_string())
            .filter(|outer| index.has(outer));
    }
    found
}

/// `isDirectlyOrIndirectlyLocal`: declared inside a method, an initializer, a lambda or an anonymous class.
pub fn local(class: Node) -> bool {
    let mut current = parent(class);
    while let Some(node) = current {
        match node.kind() {
            "block" | "constructor_body" | "lambda_expression" | "switch_block" | "static_initializer" => return true,
            "class_body"
                if parent(node)
                    .is_some_and(|above| matches!(above.kind(), "object_creation_expression" | "enum_constant")) =>
            {
                return true;
            }
            _ => {}
        }
        current = parent(node);
    }
    false
}
