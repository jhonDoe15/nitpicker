//! The element type javac infers from the varargs arguments is a supertype of each of them. When the method's one type
//! variable is bound by nothing else (no other parameter, and no result the context can type), and what the arguments
//! share is `Object`, or one type below the others with no generic class or interface among them (nor one nested in a
//! generic class), every choice is reifiable and javac has nothing to warn about. Two shared types neither of which
//! extends the other make an intersection, which javac does warn about. A conditional or a switch passed as an argument
//! gives javac each of its branches, which the engine does not take apart.
use super::super::Unchecked;
use crate::engine::source::parent;
use crate::java::types::expr::unwrap;
use crate::java::types::model::{Method, Type};
use std::collections::HashSet;
use tree_sitter::Node;

pub fn reifiable_whatever_inferred(
    unchecked: &Unchecked,
    call: Node,
    method: &Method,
    element: &Type,
    passed: &[Node],
) -> bool {
    let Type::Variable(name) = element else { return false };
    let names = std::slice::from_ref(name);
    let typed_result = super::mentions_any(&method.generic_returns, names)
        && parent(call).is_none_or(|holder| holder.kind() != "expression_statement");
    let others = method.generic_parameters[..method.generic_parameters.len() - 1]
        .iter()
        .any(|kind| super::mentions_any(kind, names));
    let branches = passed
        .iter()
        .any(|argument| matches!(unwrap(*argument).kind(), "ternary_expression" | "switch_expression"));
    if method.type_parameters.len() != 1
        || call.child_by_field_name("type_arguments").is_some()
        || typed_result
        || others
        || branches
    {
        return false;
    }
    let index = unchecked.lint.index;
    let mut shared: Option<HashSet<String>> = None;
    for argument in passed {
        let Some(Type::Class(name, _)) = unchecked.resolver.type_of(*argument).map(Type::boxed) else {
            return false;
        };
        if index.get(&name).is_none() || !index.complete(&name) {
            return false;
        }
        let mut supertypes: HashSet<String> = index.lineage(&name).iter().cloned().collect();
        supertypes.insert(name);
        shared = Some(match shared {
            Some(before) => &before & &supertypes,
            None => supertypes,
        });
    }
    shared.is_some_and(|mut shared| {
        shared.remove(crate::java::types::model::OBJECT);
        shared.is_empty()
            || shared.iter().any(|least| {
                let lineage = index.lineage(least);
                shared.iter().all(|name| name == least || lineage.contains(name))
            }) && shared.iter().all(|name| {
                !index.generic(name)
                    && !super::super::super::cast::generic_outer(unchecked.lint, &Type::class(name))
            })
    })
}

/// An argument cast to an intersection, which the engine types as the first of its types.
pub fn casts_to_intersection(passed: &[Node]) -> bool {
    passed.iter().map(|argument| unwrap(*argument)).any(|argument| {
        argument.kind() == "cast_expression"
            && argument.children_by_field_name("type", &mut argument.walk()).count() > 1
    })
}
