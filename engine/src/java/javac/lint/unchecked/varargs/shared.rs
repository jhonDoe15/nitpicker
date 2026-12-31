//! The element type javac infers from the varargs arguments is a supertype of each of them, wherever the call stands.
//! When what they share is `Object`, or one type below the others with no generic class or interface among them (nor
//! one nested in a generic class), every choice is reifiable and javac has nothing to warn about, whatever the target
//! type. Two shared types neither of which extends the other make an intersection, which javac does warn about.
use super::super::Unchecked;
use crate::java::types::model::Type;
use std::collections::HashSet;
use tree_sitter::Node;

pub fn reifiable_whatever_inferred(unchecked: &Unchecked, passed: &[Node]) -> bool {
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
