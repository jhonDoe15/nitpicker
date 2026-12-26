//! The type arguments of a class instance creation, diamond included, the way javac infers them from the place it stands in.
use super::Context;
use crate::java::types::model::Type;
use crate::java::types::model::{Bindings, ClassInfo};
use tree_sitter::Node;

/// The type arguments of the created class, or empty for a raw type; `None` when they cannot be told.
pub fn created_arguments(context: &Context, creation: Node) -> Option<Vec<Type>> {
    let written_node = creation.child_by_field_name("type")?;
    let Type::Class(name, given) = context.resolver.type_node(written_node)? else {
        return None;
    };
    if !given.is_empty() || written_node.kind() != "generic_type" {
        return Some(given);
    }
    let info = context.resolver.index.get(&name)?;
    if info.type_parameters.is_empty() {
        return Some(Vec::new());
    }
    let expected = expected_arguments(context, creation, (&name, info));
    if expected.is_some() {
        return expected;
    }
    match context.resolver.type_of(creation)? {
        Type::Class(_, arguments) => Some(arguments),
        _ => None,
    }
}

/// The type arguments that make the created class the type expected in its place.
fn expected_arguments(context: &Context, creation: Node, (name, info): (&str, &ClassInfo)) -> Option<Vec<Type>> {
    let Type::Class(target, wanted) = context.resolver.expected(creation)? else {
        return None;
    };
    let variables = info.type_parameters.iter().map(|(own, _)| Type::Variable(own.clone()));
    let variables: Vec<Type> = variables.collect();
    let created = Type::Class(name.to_string(), variables.clone());
    let upward = context.resolver.index.arguments_as(&created, &target)?;
    let fixed = upward
        .iter()
        .zip(&wanted)
        .filter_map(|(pattern, actual)| match pattern {
            Type::Variable(own) => Some((own.clone(), actual.clone())),
            _ => None,
        });
    let map: Bindings = fixed.collect();
    (!map.is_empty()).then(|| variables.iter().map(|variable| variable.substitute(&map)).collect())
}
