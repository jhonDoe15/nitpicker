//! What happens to an element: where it is rendered, followed through the variables and functions of its file, or
//! that code may give it to any parent.
use super::syntax::{callee_name, is_function_expression, is_wrapper_call, text, unwrap_expression};
use super::uses::{ASSIGNING, Uses, is_function};
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;

/// Calls that render the element they are given.
const RENDERING: [&str; 3] = ["createPortal", "hydrateRoot", "render"];
/// How many names of variables and functions are followed for one element, all its branches together.
const FOLLOWED: usize = 20;

#[derive(Clone, Copy, PartialEq)]
pub enum Placement {
    /// Below another element, or what a component gives back.
    Rendered,
    /// Below another element by its name or in a list, as something that element may hand on.
    Passed,
    /// What a function gives back to code that is not followed.
    Returned,
    /// Given to code that is not followed.
    Held,
}

enum Step {
    At(Placement),
    /// The value goes on as the value of this node.
    Outwards(u32),
    /// The value goes on at these places, where its name is used.
    Through(Vec<u32>),
}

pub fn is_component_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
}

fn is_operator(table: &NodeTable, binary: u32, kinds: &[u32]) -> bool {
    table
        .child(binary, "operatorToken")
        .is_some_and(|operator| kinds.contains(&table.kind(operator)))
}

const CHOOSING: [u32; 3] = [
    K::AMPERSAND_AMPERSAND_TOKEN,
    K::BAR_BAR_TOKEN,
    K::QUESTION_QUESTION_TOKEN,
];
const COMPARING: [u32; 4] = [
    K::EQUALS_EQUALS_TOKEN,
    K::EXCLAMATION_EQUALS_TOKEN,
    K::EQUALS_EQUALS_EQUALS_TOKEN,
    K::EXCLAMATION_EQUALS_EQUALS_TOKEN,
];
/// Calls that give back what the function they are given gives back.
const HANDING_BACK: [&str; 4] = ["flatMap", "map", "useCallback", "useMemo"];

/// Whether `parent` has the value of `node`, alone or in a list, as one of its own possible values.
fn is_same_value(table: &NodeTable, parent: u32, node: u32) -> bool {
    match table.kind(parent) {
        K::JSX_FRAGMENT | K::ARRAY_LITERAL_EXPRESSION => true,
        K::JSX_EXPRESSION => table
            .parent(parent)
            .is_some_and(|outer| table.kind(outer) == K::JSX_FRAGMENT),
        K::CONDITIONAL_EXPRESSION => table.child(parent, "condition") != Some(node),
        K::BINARY_EXPRESSION => {
            let is_right = table.child(parent, "right") == Some(node);
            is_operator(table, parent, &CHOOSING) || (is_right && is_operator(table, parent, &[K::COMMA_TOKEN]))
        }
        _ => unwrap_expression(table, parent) != parent,
    }
}

/// Whether `parent` only asks about the value of `node`, or gives it a new one.
fn is_only_tested(table: &NodeTable, parent: u32, node: u32) -> bool {
    match table.kind(parent) {
        K::CONDITIONAL_EXPRESSION | K::IF_STATEMENT | K::PREFIX_UNARY_EXPRESSION | K::TYPE_OF_EXPRESSION => true,
        K::BINARY_EXPRESSION => {
            let is_left = table.child(parent, "left") == Some(node);
            is_operator(table, parent, &COMPARING)
                || (is_left && is_operator(table, parent, &ASSIGNING))
                || (is_left && is_operator(table, parent, &[K::COMMA_TOKEN]))
        }
        K::PROPERTY_ACCESS_EXPRESSION => {
            callee_name(table, parent).is_some_and(|name| ["length", "push", "unshift"].contains(&name.as_str()))
        }
        K::CALL_EXPRESSION => {
            let arguments = table.listed(parent, "arguments");
            table.kind(node) == K::ARRAY_LITERAL_EXPRESSION
                && arguments
                    .windows(2)
                    .any(|pair| pair[1] == node && is_function_expression(table, pair[0]))
                && called(table, parent).is_some_and(|name| name.starts_with("use"))
        }
        _ => false,
    }
}

fn called(table: &NodeTable, call: u32) -> Option<String> {
    table
        .child(call, "expression")
        .and_then(|callee| callee_name(table, callee))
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

fn through(uses: Option<Vec<u32>>, otherwise: Placement) -> Step {
    uses.map_or(Step::At(otherwise), Step::Through)
}

/// The variable that a declaration, an assignment or `list.push(...)` around `node` gives the value to.
fn holder_of(table: &NodeTable, parent: u32, node: u32) -> Option<u32> {
    let name = match table.kind(parent) {
        K::VARIABLE_DECLARATION => table.child(parent, "name"),
        K::BINARY_EXPRESSION if is_operator(table, parent, &ASSIGNING) => table.child(parent, "left"),
        K::CALL_EXPRESSION if table.child(parent, "expression") != Some(node) => table
            .child(parent, "expression")
            .filter(|_| called(table, parent).is_some_and(|name| name == "push" || name == "unshift"))
            .and_then(|callee| table.child(callee, "expression")),
        _ => None,
    };
    name.filter(|name| table.kind(*name) == K::IDENTIFIER)
}

/// The places where a component is called like a function, which gives its element to the caller.
fn calls_of(uses: &Uses, function: u32) -> Vec<u32> {
    let table = uses.table;
    let outer = std::iter::successors(table.parent(function), |node| table.parent(*node));
    let holder = outer
        .take_while(|node| table.kind(*node) == K::VARIABLE_DECLARATION || unwrap_expression(table, *node) != *node)
        .find(|node| table.kind(*node) == K::VARIABLE_DECLARATION);
    let name = table
        .child(function, "name")
        .or_else(|| holder.and_then(|holder| table.child(holder, "name")));
    let found = name
        .filter(|_| table.kind(function) != K::METHOD_DECLARATION)
        .and_then(|name| uses.of_variable(name));
    let mut found = found.unwrap_or_default();
    found.retain(|node| {
        table.parent(*node).is_some_and(|parent| {
            table.kind(parent) == K::CALL_EXPRESSION && table.child(parent, "expression") == Some(*node)
        })
    });
    found
}

fn step(uses: &Uses, parent: u32, node: u32) -> Step {
    let table = uses.table;
    let kind = table.kind(parent);
    let not_followed = if is_function(table.kind(node)) {
        Placement::Returned
    } else {
        Placement::Held
    };
    if kind == K::FUNCTION_DECLARATION {
        return through(
            table.child(parent, "name").and_then(|name| uses.of_variable(name)),
            Placement::Returned,
        );
    }
    if kind == K::GET_ACCESSOR {
        return Step::At(Placement::Returned);
    }
    if matches!(kind, K::METHOD_DECLARATION | K::PROPERTY_DECLARATION) {
        return through(uses.of_member(parent), Placement::Returned);
    }
    if matches!(kind, K::JSX_EXPRESSION | K::JSX_ELEMENT | K::EXPRESSION_STATEMENT) {
        return Step::At(Placement::Rendered);
    }
    if let Some(name) = holder_of(table, parent, node) {
        if kind == K::CALL_EXPRESSION && !uses.holds_only_new_lists(name) {
            return Step::At(Placement::Held);
        }
        let mut places = uses.of_variable(name);
        if kind == K::BINARY_EXPRESSION {
            places.iter_mut().for_each(|places| places.push(parent));
        }
        return through(places, not_followed);
    }
    if kind == K::CALL_EXPRESSION {
        let is_called = table.child(parent, "expression") == Some(node);
        let name = called(table, parent).unwrap_or_default();
        if is_called || (is_function(table.kind(node)) && HANDING_BACK.contains(&name.as_str())) {
            return Step::Outwards(parent);
        }
        if RENDERING.contains(&name.as_str()) {
            return Step::At(Placement::Rendered);
        }
    }
    Step::At(not_followed)
}

/// The places an element ends up at, followed outwards from its opening tag, each with what happens to it there.
pub fn placements_of(uses: &Uses, tag: u32) -> Vec<(u32, Placement)> {
    let table = uses.table;
    let whole = table.parent(tag).filter(|_| table.kind(tag) == K::JSX_OPENING_ELEMENT);
    let mut pending = vec![whole.unwrap_or(tag)];
    let (mut found, mut seen, mut followed, mut is_held) = (Vec::new(), HashSet::new(), 0, false);
    while let Some(node) = pending.pop() {
        let Some(parent) = table.parent(node).filter(|_| seen.insert(node)) else {
            continue;
        };
        if is_same_value(table, parent, node) {
            is_held |= table.kind(parent) == K::ARRAY_LITERAL_EXPRESSION;
            pending.push(parent);
            continue;
        }
        if is_only_tested(table, parent, node) {
            continue;
        }
        let returned = returned_by(table, parent, node);
        if let Some(function) = returned.filter(|function| is_component(table, *function)) {
            found.push((node, Placement::Rendered));
            pending.extend(calls_of(uses, function));
            is_held = true;
            continue;
        }
        let next = match returned {
            Some(function) if is_function_expression(table, function) => Step::Outwards(function),
            Some(function) => step(uses, function, node),
            None => step(uses, parent, node),
        };
        match next {
            Step::At(Placement::Rendered) if is_held => found.push((node, Placement::Passed)),
            Step::At(placement) => found.push((node, placement)),
            Step::Outwards(outer) => pending.push(outer),
            Step::Through(_) if followed >= FOLLOWED => found.push((node, Placement::Held)),
            Step::Through(places) => {
                followed += 1;
                is_held = true;
                pending.extend(places);
            }
        }
    }
    found
}
