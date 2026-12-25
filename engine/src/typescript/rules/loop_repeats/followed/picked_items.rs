//! `picked-items.mts`: whether a call takes the item of the pass, itself or through a variable of the pass.
use crate::typescript::rules::loop_repeats::names::{
    descendants, is_consuming_call, is_function, name_of, pattern_names,
};
use crate::typescript::rules::loop_repeats::paging::is_reference;
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashSet;

pub type Binding<'v> = (Node<'v>, Node<'v>);

fn bindings<'v>(nodes: &[Node<'v>], kind: &str, target: &str, value: &str) -> Vec<Binding<'v>> {
    nodes
        .iter()
        .filter(|node| node.is(kind))
        .filter_map(|node| node.node(target).zip(node.node(value)))
        .collect()
}

pub fn declared_bindings<'v>(nodes: &[Node<'v>]) -> Vec<Binding<'v>> {
    bindings(nodes, "VariableDeclarator", "id", "init")
}

pub fn assigned_bindings<'v>(nodes: &[Node<'v>]) -> Vec<Binding<'v>> {
    bindings(nodes, "AssignmentExpression", "left", "right")
}

/// `picksItem`: a read by index, or a call that takes the next item out of a list.
pub fn picks_item(node: Node) -> bool {
    let by_name = node
        .node("property")
        .is_some_and(|key| key.is("Literal") && matches!(key.get("value"), Value::Text(..)));
    (node.is("MemberExpression") && node.flag("computed") && !by_name) || is_consuming_call(node)
}

fn reads(value: Node, names: &HashSet<String>, picks: &dyn Fn(Node) -> bool) -> bool {
    descendants(value, is_function).into_iter().any(|node| {
        picks(node) || (is_reference(node) && name_of(Some(node)).is_some_and(|name| names.contains(&name)))
    })
}

/// `takesPicked`: an input holds a picked value, or a variable that a binding gives one.
pub fn takes_picked(inputs: &[Node], bindings: &[Binding], picks: &dyn Fn(Node) -> bool) -> bool {
    let mut names = HashSet::new();
    for (target, value) in bindings {
        if reads(*value, &names, picks) {
            names.extend(pattern_names(Some(*target)));
        }
    }
    inputs.iter().any(|input| reads(*input, &names, picks))
}
