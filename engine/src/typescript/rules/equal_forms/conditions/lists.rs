//! Conditions on a list: a real array, without holes, and not one written out in the code.
use super::super::Facts;
use super::super::origins::has_holes;
use crate::typescript::rules::repeated_runs::{is_function, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator};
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
    let Some(kinds) = arrays(&mut types, node) else {
        return false;
    };
    let elements: Vec<Type> = kinds.iter().flat_map(|kind| types.type_arguments(kind)).collect();
    !elements.is_empty()
        && elements
            .iter()
            .all(|element| types.parts(element).iter().all(|part| part.flags & EMPTY == 0))
}

pub fn is_dense<'a>(facts: Facts<'a>, node: Node<'a>) -> bool {
    !has_holes(facts, node) && has_full_elements(facts, node)
}

fn is_literal_list(node: Node) -> bool {
    let value = unwrapped(node);
    value.is("ArrayExpression")
        && !value
            .nodes("elements")
            .iter()
            .any(|element| element.is("SpreadElement"))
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
    let init = definition
        .and_then(|definition| definition.node.node("init"))
        .filter(|init| !is_function(*init));
    init.is_some_and(|init| is_literal_list(init) && !unwrapped(init).list("elements").is_empty())
}
