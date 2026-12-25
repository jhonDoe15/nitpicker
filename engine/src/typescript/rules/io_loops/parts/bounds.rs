//! `slice-bounds.mts`: a slice bound that is computed anew from the item of the pass, so that the slice doesn't move
//! along the list.
use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::loop_repeats::bounded::pass_changes::{pass_nodes, target_names, written_target};
use crate::typescript::rules::loop_repeats::followed::picked_items::{
    Binding, assigned_bindings, declared_bindings, picks_item, takes_picked,
};
use crate::typescript::rules::loop_repeats::names::{callee_name, descendants, is_function, name_of, pattern_names};
use crate::typescript::rules::loop_repeats::paging::is_reference;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::type_flags;
use std::cell::RefCell;
use std::collections::HashSet;

const CONVERSIONS: [&str; 4] = ["Number", "parseInt", "parseFloat", "get"];
const ARITHMETIC: &str = "Math";
const LENGTH: &str = "length";
const SIZES: [&str; 3] = [LENGTH, "size", "count"];

fn declared<'v>(declaration: Option<Node<'v>>) -> Vec<Node<'v>> {
    let declaration = declaration.filter(|declaration| declaration.is("VariableDeclaration"));
    let declarators = declaration
        .map(|declaration| declaration.nodes("declarations"))
        .unwrap_or_default();
    declarators
        .into_iter()
        .filter_map(|declarator| declarator.node("id"))
        .collect()
}

fn item_names(found: &Site) -> HashSet<String> {
    let patterns = match found {
        Site::Callback(callback) => callback.nodes("params").into_iter().take(1).collect(),
        Site::Loop(lp) if lp.is("ForOfStatement") || lp.is("ForInStatement") => declared(lp.node("left")),
        Site::Loop(_) => Vec::new(),
    };
    patterns
        .into_iter()
        .flat_map(|pattern| pattern_names(Some(pattern)))
        .collect()
}

fn counter_names(found: &Site) -> HashSet<String> {
    let patterns = match found {
        Site::Callback(callback) => callback.nodes("params").into_iter().skip(1).collect(),
        Site::Loop(lp) if lp.is("ForStatement") => declared(lp.node("init")),
        Site::Loop(_) => Vec::new(),
    };
    patterns
        .into_iter()
        .flat_map(|pattern| pattern_names(Some(pattern)))
        .collect()
}

fn is_measure(node: Node) -> bool {
    if node.is("MemberExpression") {
        return callee_name(Some(node)) == LENGTH;
    }
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
        return false;
    };
    if node.nodes("arguments").is_empty() {
        return SIZES.contains(&callee_name(Some(callee)).as_str());
    }
    let computes = callee.is("MemberExpression") && callee_name(callee.node("object")) == ARITHMETIC;
    !computes && !CONVERSIONS.contains(&callee_name(Some(callee)).as_str())
}

fn is_read_of(node: Node, name: &str) -> bool {
    let written = node.parent().is_some_and(|parent| {
        parent.is("AssignmentExpression") && parent.node("left").is_some_and(|left| left == node)
    });
    !written && callee_name(Some(node)) == name
}

fn stepped_names(nodes: &[Node], bindings: &[Binding]) -> Vec<String> {
    let names_of = |node: &Node| {
        let names = written_target(*node)
            .map(|target| target_names(Some(target)))
            .unwrap_or_default();
        let steps = !node.is("AssignmentExpression") || node.text("operator").as_deref() != Some("=");
        let reads_itself = |name: &String| takes_picked(&[*node], bindings, &|each| is_read_of(each, name));
        names
            .into_iter()
            .filter(|name| steps || reads_itself(name))
            .collect::<Vec<_>>()
    };
    nodes.iter().flat_map(names_of).collect()
}

fn is_index(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.is("MemberExpression")
            && parent.flag("computed")
            && parent.node("property").is_some_and(|property| property == node)
    })
}

fn fields_read(bound: Node, target: Node) -> Vec<String> {
    let names = pattern_names(Some(target));
    let read = |node: Node| {
        if !target.is("Identifier") {
            return name_of(Some(node)).filter(|name| is_reference(node) && names.contains(name));
        }
        let object = node
            .node("object")
            .filter(|object| node.is("MemberExpression") && is_reference(*object))?;
        name_of(Some(object)).filter(|name| names.contains(name))?;
        Some(callee_name(Some(node))).filter(|name| !name.is_empty())
    };
    descendants(bound, is_function).into_iter().filter_map(read).collect()
}

/// `isRange`: the start and the end are two fields of one value that the pass works out.
pub fn is_range(bounds: &[Node], found: &Site) -> bool {
    let [start, end, ..] = bounds else { return false };
    declared_bindings(&pass_nodes(found.node()))
        .into_iter()
        .any(|(target, _)| {
            let ends = fields_read(*end, target);
            fields_read(*start, target)
                .iter()
                .any(|from| ends.iter().any(|to| to != from))
        })
}

/// `measuresItem`: the bound is a length of the item, or what a function works out from it, and no counter, no
/// variable that the loop raises and nothing of the list itself is in it.
pub fn measures_item(types: &RefCell<Types>, bound: Node, source: Node, found: &Site) -> bool {
    let nodes = pass_nodes(found.node());
    let mut bindings = declared_bindings(&nodes);
    bindings.extend(assigned_bindings(&nodes));
    let items = item_names(found);
    let is_item = |node: Node| {
        let named = is_reference(node) && name_of(Some(node)).is_some_and(|name| items.contains(&name));
        picks_item(node) || (named && !types.borrow_mut().has_only_type_flags(node, type_flags::NUMBER_LIKE))
    };
    if !takes_picked(&[bound], &bindings, &|node| {
        is_measure(node) && takes_picked(&[node], &bindings, &is_item)
    }) {
        return false;
    }
    let mut moving = counter_names(found);
    moving.extend(stepped_names(&nodes, &bindings));
    moving.extend(target_names(Some(source)));
    !takes_picked(&[bound], &bindings, &|node| {
        moving.contains(&callee_name(Some(node))) && !is_index(node)
    })
}
