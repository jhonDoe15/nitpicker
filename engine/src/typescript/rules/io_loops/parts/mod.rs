//! `chunked-loops.mts`: a call that takes a whole part of the list, itself or in an earlier step of its chain.
mod bounds;
mod indexed;
pub mod lists;
mod slices;
pub mod values;

use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::loop_repeats::bounded::pass_changes::pass_nodes;
use crate::typescript::rules::loop_repeats::chains::inputs_so_far;
use crate::typescript::rules::loop_repeats::names::{
    callee_name, descendants, is_function, name_of, never, pattern_identifiers,
};
use crate::typescript::rules::support::nodes::{TYPE_WRAPPERS, unwrap};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::type_flags;
use indexed::held::is_held_part;
use indexed::made::with_made_parts;
use lists::{holds_parts, makes_parts};
use oxc_semantic::SymbolId;
use slices::is_part_slice;
use std::cell::RefCell;
use values::Values;

fn variables_of(scopes: &Scopes, pattern: Option<Node>) -> Vec<SymbolId> {
    pattern_identifiers(pattern)
        .into_iter()
        .filter_map(|identifier| scopes.variable_named(identifier))
        .collect()
}

/// `hasArrayType(node, false) === 'yes'`; `None` when the compiler refused.
fn has_array_type(types: &RefCell<Types>, node: Node) -> Option<bool> {
    let mut types = types.borrow_mut();
    if !types.asks_types() {
        return Some(false);
    }
    let Some(members) = types.non_nullable_members(node.start(), node.end()) else {
        types.refuse("the compiler gives no type for a part of a list");
        return None;
    };
    Some(members.iter().all(|member| types.is_array_type(member)))
}

fn is_typed_chunk(types: &RefCell<Types>, node: Option<Node>) -> Option<bool> {
    node.filter(|node| node.is("Identifier"))
        .map_or(Some(false), |node| has_array_type(types, node))
}

/// The second element of `[index, part]` over `parts.entries()`.
fn entry_part<'v>(scopes: &Scopes<'_, 'v>, lp: Node<'v>, item: Option<Node<'v>>) -> Option<Node<'v>> {
    let right = lp.node("right").filter(|right| right.is("CallExpression"))?;
    let callee = right.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let item = item.filter(|item| item.is("ArrayPattern"))?;
    if callee_name(Some(callee)) != "entries" || !holds_parts(scopes, callee.node("object")?) {
        return None;
    }
    item.list("elements").get(1).copied().flatten()
}

fn is_plain_value(types: &RefCell<Types>, node: Node) -> bool {
    types
        .borrow_mut()
        .has_only_type_flags(node, type_flags::STRING_LIKE | type_flags::NUMBER_LIKE)
}

fn for_of_chunks<'v>(types: &RefCell<Types>, scopes: &Scopes<'_, 'v>, lp: Node<'v>) -> Option<Vec<SymbolId>> {
    let Some(left) = lp.node("left") else {
        return Some(Vec::new());
    };
    let declares = left.is("VariableDeclaration");
    let item = if declares {
        left.nodes("declarations").first().and_then(|first| first.node("id"))
    } else {
        Some(left)
    };
    let is_text = |node| Values { types, scopes }.is_text(node);
    if let Some(entry) = entry_part(scopes, lp, item).filter(|entry| declares && !is_plain_value(types, *entry)) {
        return Some(variables_of(scopes, Some(entry)));
    }
    if !(lp.node("right").is_some_and(|right| holds_parts(scopes, right)) && !item.is_some_and(is_text)
        || is_typed_chunk(types, item)?)
    {
        return Some(Vec::new());
    }
    if declares {
        return Some(variables_of(scopes, item));
    }
    let outer = left
        .name()
        .filter(|_| left.is("Identifier"))
        .and_then(|name| scopes.variable_by_name(&name, left.start()));
    Some(outer.into_iter().collect())
}

/// `iteratedBy`: what the callback's call iterates, the first argument for `Array.from(items, callback)`.
fn iterated_by(callback: Node) -> Option<Node> {
    let call = callback.parent().filter(|call| call.is("CallExpression"))?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let object = callee.node("object")?;
    let method = callee_name(Some(callee));
    let owner = name_of(Some(object)).unwrap_or_default();
    let takes_list = (method == "from" && owner == "Array")
        || (matches!(method.as_str(), "map" | "forEach") && matches!(owner.as_str(), "_" | "lodash"));
    if takes_list {
        call.nodes("arguments").first().copied()
    } else {
        Some(object)
    }
}

fn callback_chunks<'v>(types: &RefCell<Types>, scopes: &Scopes<'_, 'v>, callback: Node<'v>) -> Option<Vec<SymbolId>> {
    let Some(param) = callback.list("params").first().copied().flatten() else {
        return Some(Vec::new());
    };
    let is_chunk = iterated_by(callback).is_some_and(|iterated| holds_parts(scopes, iterated))
        && !Values { types, scopes }.is_text(param)
        || is_typed_chunk(types, Some(param))?;
    Some(if is_chunk {
        variables_of(scopes, Some(param))
    } else {
        Vec::new()
    })
}

fn holds_slice<'v>(values: Values<'_, '_, 'v>, declarator: Node<'v>, found: &Site) -> Option<bool> {
    let Some(init) = declarator.node("init") else {
        return Some(false);
    };
    if !declarator.node("id").is_some_and(|id| id.is("Identifier")) {
        return is_part_slice(values.types, init, found);
    }
    if is_held_part(values, unwrap(init, TYPE_WRAPPERS), found)? {
        return Some(true);
    }
    for node in descendants(init, is_function) {
        if is_part_slice(values.types, node, found)? && values.is_made_from(init, node)? {
            return Some(true);
        }
    }
    Some(false)
}

fn part_variables<'v>(types: &RefCell<Types>, scopes: &Scopes<'_, 'v>, found: &Site<'v>) -> Option<Vec<SymbolId>> {
    let mut variables = match found {
        Site::Callback(callback) => callback_chunks(types, scopes, *callback)?,
        Site::Loop(lp) if lp.is("ForOfStatement") => for_of_chunks(types, scopes, *lp)?,
        Site::Loop(_) => Vec::new(),
    };
    for declarator in pass_nodes(found.node())
        .into_iter()
        .filter(|node| node.is("VariableDeclarator"))
    {
        if holds_slice(Values { types, scopes }, declarator, found)? {
            variables.extend(variables_of(scopes, declarator.node("id")));
        }
    }
    Some(variables)
}

fn cuts_part<'v>(values: Values<'_, '_, 'v>, node: Node<'v>, found: &Site<'v>) -> Option<bool> {
    Some(
        is_part_slice(values.types, node, found)?
            || is_held_part(values, node, found)? && values.is_whole_part(node)?,
    )
}

fn takes_variable(values: Values, inputs: &[Node], parts: &[SymbolId]) -> Option<bool> {
    for part in parts {
        for reference in values.scopes.references(*part) {
            let taken = inputs.iter().any(|input| input.contains(reference.identifier));
            if taken && values.is_whole_part(reference.identifier)? {
                return Some(true);
            }
        }
    }
    Some(false)
}

fn makes_part_inline<'v>(values: Values<'_, '_, 'v>, inputs: &[Node<'v>], found: &Site<'v>) -> Option<bool> {
    for node in inputs.iter().flat_map(|input| descendants(*input, never)) {
        if makes_parts(node) || cuts_part(values, node, found)? {
            return Some(true);
        }
    }
    Some(false)
}

/// Whether a query takes a part that the pass holds or cuts, so that its rows are a part too.
fn queries_part<'v>(values: Values<'_, '_, 'v>, query: Node<'v>, parts: &[SymbolId], found: &Site<'v>) -> Option<bool> {
    let inputs = inputs_so_far(query);
    if takes_variable(values, &inputs, parts)? {
        return Some(true);
    }
    for node in inputs.iter().flat_map(|input| descendants(*input, never)) {
        if cuts_part(values, node, found)? {
            return Some(true);
        }
    }
    Some(false)
}

/// `passesChunk`; `None` when the compiler refused.
pub fn passes_chunk<'v>(
    types: &RefCell<Types>,
    scopes: &Scopes<'_, 'v>,
    call: Node<'v>,
    found: &Site<'v>,
) -> Option<bool> {
    let values = Values { types, scopes };
    let inputs = inputs_so_far(call);
    if makes_part_inline(values, &inputs, found)? {
        return Some(true);
    }
    let parts = with_made_parts(values, part_variables(types, scopes, found)?, found)?;
    takes_variable(values, &inputs, &parts)
}
