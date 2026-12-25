//! What the project's own library says: the collection a value is by type, and whether a method exists there.
use super::super::Facts;
use super::super::compiled::Owner;
use super::values::members;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;

fn is_library(types: &mut Types, kind: &Type, names: &[&str]) -> bool {
    kind.symbol.is_some()
        && types.symbol(kind).is_some_and(|symbol| {
            names.contains(&symbol.name.as_str())
                && symbol
                    .declarations
                    .first()
                    .is_some_and(|declaration| types.file_kind(declaration).default_library)
        })
}

/// Whether every type the value can have is one of these types of the default library.
fn is_one_of(facts: Facts, node: Node, names: &[&str]) -> bool {
    let mut types = facts.types.borrow_mut();
    let kinds = members(&mut types, node);
    !kinds.is_empty() && kinds.iter().all(|kind| is_library(&mut types, kind, names))
}

pub fn is_map_or_set(facts: Facts, node: Node) -> bool {
    is_one_of(facts, node, &["Map", "ReadonlyMap", "Set", "ReadonlySet"])
}

pub fn is_set(facts: Facts, node: Node) -> bool {
    is_one_of(facts, node, &["Set", "ReadonlySet"])
}

/// Whether the owner of a method of the cheaper form has it under the project's `lib` setting.
pub fn declares<'v>(
    facts: Facts,
    node: Node<'v>,
    owner: &Owner,
    method: &str,
    part: &dyn Fn(&str) -> Option<Node<'v>>,
) -> bool {
    let place = match owner {
        Owner::Hole(name) => part(name),
        Owner::Global(name) => node
            .subtree()
            .find(|child| child.is("Identifier") && child.name().as_deref() == Some(name.as_str())),
    };
    let Some(place) = place else { return false };
    let mut types = facts.types.borrow_mut();
    let Some(kind) = types.type_at(place.start(), place.end()) else {
        return false;
    };
    let Some(kind) = types.non_nullable(&kind) else {
        return false;
    };
    let kinds = types.parts(&kind);
    kinds.iter().all(|kind| types.property(kind, method).is_some())
}
