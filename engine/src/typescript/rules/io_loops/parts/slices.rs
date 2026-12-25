//! `part-slices.mts`: a slice that moves along a list from pass to pass, or cuts the list down, and holds more than
//! one item. A slice of the text of one item is none.
use super::bounds::{is_range, measures_item};
use super::has_array_type;
use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::loop_repeats::bounded::pass_changes::{changing_names, own_names, pass_nodes};
use crate::typescript::rules::loop_repeats::names::{callee_name, name_of, referenced_names};
use crate::typescript::rules::loop_repeats::paging::names_in;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::typed::types::Types;
use std::cell::RefCell;

const SPLICE: &str = "splice";
const SLICES: [&str; 3] = ["slice", SPLICE, "subarray"];

struct Slice<'v> {
    method: String,
    source: Node<'v>,
    bounds: Vec<Node<'v>>,
}

fn slice_of(node: Node) -> Option<Slice> {
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    let method = callee_name(Some(callee));
    SLICES.contains(&method.as_str()).then_some(())?;
    Some(Slice {
        method,
        source: callee.node("object")?,
        bounds: node.nodes("arguments"),
    })
}

fn is_number(node: Option<Node>, value: f64) -> bool {
    node.is_some_and(|node| node.is("Literal") && node.get("value") == Value::Number(value))
}

fn ends_one_after(start: Node, end: Node) -> bool {
    if end.is("BinaryExpression") {
        let same = end.node("left").is_some_and(|left| {
            left.is("Identifier") && start.is("Identifier") && name_of(Some(left)) == name_of(Some(start))
        });
        return same && end.text("operator").as_deref() == Some("+") && is_number(end.node("right"), 1.0);
    }
    is_number(Some(start), 0.0) && is_number(Some(end), 1.0)
}

fn takes_one_item(slice: &Slice) -> bool {
    let [start, end, ..] = slice.bounds.as_slice() else {
        return false;
    };
    if slice.method == SPLICE {
        is_number(Some(*end), 1.0)
    } else {
        ends_one_after(*start, *end)
    }
}

fn is_cut_down(source: Node, found: &Site) -> bool {
    let name = callee_name(Some(source));
    !name.is_empty()
        && pass_nodes(found.node()).into_iter().any(|node| {
            if node.is("AssignmentExpression") {
                return callee_name(node.node("left")) == name
                    && node
                        .node("right")
                        .is_some_and(|right| referenced_names(right).contains(&name));
            }
            slice_of(node).is_some_and(|slice| slice.method == SPLICE && callee_name(Some(slice.source)) == name)
        })
}

fn walks_over(source: Node, found: &Site) -> bool {
    let Site::Loop(lp) = found else { return false };
    let name = callee_name(Some(source));
    lp.is("ForOfStatement") && !name.is_empty() && callee_name(lp.node("right")) == name
}

fn moves_along(types: &RefCell<Types>, slice: &Slice, found: &Site) -> Option<bool> {
    let source_names = referenced_names(slice.source);
    let changing = changing_names(types, found)?;
    let walked = walks_over(slice.source, found);
    let range = is_range(&slice.bounds, found);
    let moves = slice.bounds.iter().enumerate().any(|(position, bound)| {
        let changes = |name| !source_names.contains(name) && ((position == 0 && walked) || changing.contains(name));
        referenced_names(*bound).iter().any(changes) && (range || !measures_item(types, *bound, slice.source, found))
    });
    if !moves {
        return Some(false);
    }
    if names_in(slice.source).is_disjoint(&own_names(found)) {
        Some(true)
    } else {
        has_array_type(types, slice.source)
    }
}

/// `isPartSlice`; `None` when the compiler refused.
pub fn is_part_slice(types: &RefCell<Types>, node: Node, found: &Site) -> Option<bool> {
    let Some(slice) = slice_of(node).filter(|slice| !takes_one_item(slice)) else {
        return Some(false);
    };
    Some(slice.method == SPLICE || is_cut_down(slice.source, found) || moves_along(types, &slice, found)?)
}
