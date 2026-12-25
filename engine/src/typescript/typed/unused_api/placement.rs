//! What happens to an element where it is written: rendered in place, or handed to code that may give it to any parent.
use super::syntax::{callee_name, is_wrapper_call, text, unwrap_expression};
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;

/// Calls that render the element they are given.
const RENDERING: [&str; 3] = ["createPortal", "hydrateRoot", "render"];

#[derive(Clone, Copy, PartialEq)]
pub enum Placement {
    /// Below another element, or what a component gives back.
    Rendered,
    /// What a function other than a component gives back.
    Returned,
    /// Held by a variable, a list or an object, or given to a call.
    Held,
}

pub fn is_component_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
}

fn is_function(kind: u32) -> bool {
    matches!(
        kind,
        K::ARROW_FUNCTION
            | K::FUNCTION_EXPRESSION
            | K::FUNCTION_DECLARATION
            | K::METHOD_DECLARATION
            | K::GET_ACCESSOR
            | K::CONSTRUCTOR
    )
}

/// Whether `parent` has the value of `node` as one of its own possible values.
fn is_same_value(table: &NodeTable, parent: u32, node: u32) -> bool {
    match table.kind(parent) {
        K::JSX_FRAGMENT => true,
        K::JSX_EXPRESSION => table.parent(parent).is_some_and(|outer| table.kind(outer) == K::JSX_FRAGMENT),
        K::CONDITIONAL_EXPRESSION => table.child(parent, "condition") != Some(node),
        K::BINARY_EXPRESSION => table.child(parent, "operatorToken").is_some_and(|operator| {
            matches!(table.kind(operator), K::AMPERSAND_AMPERSAND_TOKEN | K::BAR_BAR_TOKEN | K::QUESTION_QUESTION_TOKEN)
        }),
        _ => unwrap_expression(table, parent) != parent,
    }
}

fn is_component(table: &NodeTable, function: u32) -> bool {
    if let Some(name) = table.child(function, "name") {
        let name = text(table, name);
        return is_component_name(&name) || (table.kind(function) == K::METHOD_DECLARATION && name == "render");
    }
    if table.kind(function) == K::FUNCTION_DECLARATION {
        return true;
    }
    let holder = std::iter::successors(table.parent(function), |node| table.parent(*node))
        .find(|node| !is_wrapper_call(table, *node) && unwrap_expression(table, *node) == *node);
    holder.is_some_and(|holder| match table.kind(holder) {
        K::EXPORT_ASSIGNMENT => true,
        K::VARIABLE_DECLARATION | K::PROPERTY_DECLARATION => table
            .child(holder, "name")
            .map(|name| text(table, name))
            .is_some_and(|name| is_component_name(&name) || name == "render"),
        _ => false,
    })
}

/// The function that gives back the value at `node`, whose parent is `parent`.
fn returned_by(table: &NodeTable, parent: u32, node: u32) -> Option<u32> {
    match table.kind(parent) {
        K::ARROW_FUNCTION if table.child(parent, "body") == Some(node) => Some(parent),
        K::RETURN_STATEMENT => {
            std::iter::successors(Some(parent), |node| table.parent(*node)).find(|node| is_function(table.kind(*node)))
        }
        _ => None,
    }
}

fn call_given(table: &NodeTable, argument: u32) -> Option<u32> {
    table.parent(argument).filter(|parent| {
        table.kind(*parent) == K::CALL_EXPRESSION && table.listed(*parent, "arguments").contains(&argument)
    })
}

fn renders(table: &NodeTable, call: u32) -> bool {
    let name = table.child(call, "expression").and_then(|callee| callee_name(table, callee));
    name.is_some_and(|name| RENDERING.contains(&name.as_str()))
}

/// Follows an element outwards from its opening tag, also through a function that a call is given (`map`, `useMemo`).
pub fn placement_of(table: &NodeTable, tag: u32) -> Placement {
    let whole = table.parent(tag).filter(|parent| table.kind(*parent) == K::JSX_ELEMENT);
    let mut node = whole.unwrap_or(tag);
    while let Some(parent) = table.parent(node) {
        if is_same_value(table, parent, node) {
            node = parent;
        } else if let Some(function) = returned_by(table, parent, node) {
            if is_component(table, function) {
                return Placement::Rendered;
            }
            match call_given(table, function) {
                Some(call) => node = call,
                None => return Placement::Returned,
            }
        } else {
            let is_shown = matches!(table.kind(parent), K::JSX_EXPRESSION | K::JSX_ELEMENT | K::EXPRESSION_STATEMENT)
                || call_given(table, node).is_some_and(|call| renders(table, call));
            return if is_shown { Placement::Rendered } else { Placement::Held };
        }
    }
    Placement::Rendered
}
