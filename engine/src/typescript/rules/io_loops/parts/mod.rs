//! `chunked-loops.mts`: a call that takes a whole part of the list, itself or in an earlier step of its chain.
mod lists;
mod slices;

use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::loop_repeats::bounded::pass_changes::pass_nodes;
use crate::typescript::rules::loop_repeats::chains::inputs_so_far;
use crate::typescript::rules::loop_repeats::names::{callee_name, descendants, name_of, never, pattern_identifiers};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::typed::types::Types;
use lists::{holds_parts, makes_parts};
use oxc_semantic::SymbolId;
use slices::is_part_slice;
use std::cell::RefCell;

fn variables_of(scopes: &Scopes, pattern: Option<Node>) -> Vec<SymbolId> {
    pattern_identifiers(pattern).into_iter().filter_map(|identifier| scopes.variable_named(identifier)).collect()
}

/// `hasArrayType(node, false) === 'yes'`; `None` when the compiler refused.
fn has_array_type(types: &RefCell<Types>, node: Node) -> Option<bool> {
    let mut types = types.borrow_mut();
    let Some(members) = types.non_nullable_members(node.start(), node.end()) else {
        types.refuse("the compiler gives no type for a part of a list");
        return None;
    };
    Some(members.iter().all(|member| types.is_array_type(member)))
}

fn is_typed_chunk(types: &RefCell<Types>, node: Option<Node>) -> Option<bool> {
    node.filter(|node| node.is("Identifier")).map_or(Some(false), |node| has_array_type(types, node))
}

fn for_of_chunks<'v>(types: &RefCell<Types>, scopes: &Scopes<'_, 'v>, lp: Node<'v>) -> Option<Vec<SymbolId>> {
    let Some(left) = lp.node("left") else { return Some(Vec::new()) };
    let declares = left.is("VariableDeclaration");
    let item =
        if declares { left.nodes("declarations").first().and_then(|first| first.node("id")) } else { Some(left) };
    if !(lp.node("right").is_some_and(|right| holds_parts(scopes, right)) || is_typed_chunk(types, item)?) {
        return Some(Vec::new());
    }
    if declares {
        return Some(variables_of(scopes, item));
    }
    let outer =
        left.name().filter(|_| left.is("Identifier")).and_then(|name| scopes.variable_by_name(&name, left.start()));
    Some(outer.into_iter().collect())
}

/// `iteratedBy`: what the callback's call iterates, the first argument for `Array.from(items, callback)`.
fn iterated_by(callback: Node) -> Option<Node> {
    let call = callback.parent().filter(|call| call.is("CallExpression"))?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let object = callee.node("object")?;
    let maps_from = callee_name(Some(callee)) == "from" && name_of(Some(object)).as_deref() == Some("Array");
    if maps_from { call.nodes("arguments").first().copied() } else { Some(object) }
}

fn callback_chunks<'v>(types: &RefCell<Types>, scopes: &Scopes<'_, 'v>, callback: Node<'v>) -> Option<Vec<SymbolId>> {
    let Some(param) = callback.list("params").first().copied().flatten() else { return Some(Vec::new()) };
    let is_chunk = iterated_by(callback).is_some_and(|iterated| holds_parts(scopes, iterated))
        || is_typed_chunk(types, Some(param))?;
    Some(if is_chunk { variables_of(scopes, Some(param)) } else { Vec::new() })
}

fn part_variables<'v>(types: &RefCell<Types>, scopes: &Scopes<'_, 'v>, found: &Site<'v>) -> Option<Vec<SymbolId>> {
    let mut variables = match found {
        Site::Callback(callback) => callback_chunks(types, scopes, *callback)?,
        Site::Loop(lp) if lp.is("ForOfStatement") => for_of_chunks(types, scopes, *lp)?,
        Site::Loop(_) => Vec::new(),
    };
    for declarator in pass_nodes(found.node()).into_iter().filter(|node| node.is("VariableDeclarator")) {
        let Some(init) = declarator.node("init") else { continue };
        if is_part_slice(types, init, found)? {
            variables.extend(variables_of(scopes, declarator.node("id")));
        }
    }
    Some(variables)
}

fn makes_part_inline(types: &RefCell<Types>, inputs: &[Node], found: &Site) -> Option<bool> {
    for node in inputs.iter().flat_map(|input| descendants(*input, never)) {
        if makes_parts(node) || is_part_slice(types, node, found)? {
            return Some(true);
        }
    }
    Some(false)
}

/// `picksOneItem`: the first or another fixed item of a part (`part[0]`).
fn picks_one_item(identifier: Node) -> bool {
    let member = identifier.parent().filter(|parent| parent.is("MemberExpression") && parent.flag("computed"));
    member
        .and_then(|member| member.node("property"))
        .is_some_and(|index| index.is("Literal") && matches!(index.get("value"), Value::Number(_)))
}

/// `passesChunk`; `None` when the compiler refused.
pub fn passes_chunk<'v>(
    types: &RefCell<Types>,
    scopes: &Scopes<'_, 'v>,
    call: Node<'v>,
    found: &Site<'v>,
) -> Option<bool> {
    let inputs = inputs_so_far(call);
    if makes_part_inline(types, &inputs, found)? {
        return Some(true);
    }
    let variables = part_variables(types, scopes, found)?;
    let references =
        variables.into_iter().flat_map(|variable| scopes.references(variable)).map(|reference| reference.identifier);
    Some(
        references
            .filter(|identifier| !picks_one_item(*identifier))
            .any(|identifier| inputs.iter().any(|input| input.contains(identifier))),
    )
}
