//! Conditions on a list: a real array, without holes, and not one written out in the code.
use super::super::Facts;
use crate::typescript::rules::repeated_runs::{is_function, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator, is_global};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags;

const EMPTY: u32 =
    type_flags::UNDEFINED | type_flags::VOID | type_flags::ANY | type_flags::UNKNOWN | type_flags::TYPE_PARAMETER;

fn arrays(types: &mut Types, node: Node) -> Option<Vec<Type>> {
    let kinds = types.non_nullable_members(node.start(), node.end())?;
    (!kinds.is_empty() && kinds.iter().all(|kind| types.is_array_type(kind))).then_some(kinds)
}

pub fn is_array(facts: Facts, node: Node) -> bool {
    arrays(&mut facts.types.borrow_mut(), node).is_some()
}

fn has_full_elements(facts: Facts, node: Node) -> bool {
    let mut types = facts.types.borrow_mut();
    let Some(kinds) = arrays(&mut types, node) else { return false };
    let elements: Vec<Type> = kinds.iter().flat_map(|kind| types.type_arguments(kind)).collect();
    !elements.is_empty()
        && elements.iter().all(|element| types.parts(element).iter().all(|part| part.flags & EMPTY == 0))
}

fn is_array_constructor(facts: Facts, node: Node) -> bool {
    let callee = node.node("callee").filter(|_| node.is("NewExpression") || node.is("CallExpression"));
    callee.is_some_and(|callee| callee.name().as_deref() == Some("Array") && is_global(facts.scopes, callee))
}

/// An expression that gives a list with holes: `new Array(3)`, `Array(3)` or `[1, , 2]`.
fn makes_holes(facts: Facts, node: Node) -> bool {
    let value = unwrapped(node);
    is_array_constructor(facts, value) || (value.is("ArrayExpression") && value.list("elements").contains(&None))
}

/// `list[i] = value`, `list.length = n` and `delete list[i]` can all leave a hole.
fn is_hole_write(name: Node) -> bool {
    let Some(member) =
        name.parent().filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(name))
    else {
        return false;
    };
    let slot = member.flag("computed")
        || member.node("property").and_then(|property| property.name()).as_deref() == Some("length");
    let writes = member.parent().is_some_and(|parent| match parent.kind() {
        "AssignmentExpression" => parent.node("left") == Some(member),
        "UpdateExpression" => true,
        "UnaryExpression" => parent.text("operator").as_deref() == Some("delete"),
        _ => false,
    });
    slot && writes
}

fn is_filled_whole(facts: Facts, name: Node) -> bool {
    let Some(symbol) = variable_of(facts.scopes, name) else { return true };
    let initialized = facts
        .scopes
        .defs(symbol)
        .iter()
        .filter_map(|definition| definition.node.node("init"))
        .all(|init| !makes_holes(facts, init));
    initialized
        && facts.scopes.references(symbol).iter().all(|reference| {
            let assigned = reference
                .identifier
                .parent()
                .filter(|parent| parent.is("AssignmentExpression"))
                .and_then(|parent| parent.node("right"));
            !is_hole_write(reference.identifier) && assigned.is_none_or(|value| !makes_holes(facts, value))
        })
}

pub fn is_dense(facts: Facts, node: Node) -> bool {
    let list = unwrapped(node);
    !makes_holes(facts, list)
        && (!list.is("Identifier") || is_filled_whole(facts, list))
        && has_full_elements(facts, node)
}

fn is_literal_list(node: Node) -> bool {
    let value = unwrapped(node);
    value.is("ArrayExpression") && !value.nodes("elements").iter().any(|element| element.is("SpreadElement"))
}

/// A list whose elements are written out in the code, so short that its form does not matter. A list that starts empty
/// is filled later and does not count.
pub fn is_written_out(facts: Facts, node: Node) -> bool {
    let list = unwrapped(node);
    if is_literal_list(list) {
        return true;
    }
    let definition = first_def(facts.scopes, list).filter(|definition| {
        list.is("Identifier") && definition.kind == DefKind::Variable && is_const_declarator(definition.node)
    });
    let init = definition.and_then(|definition| definition.node.node("init")).filter(|init| !is_function(*init));
    init.is_some_and(|init| is_literal_list(init) && !unwrapped(init).list("elements").is_empty())
}
