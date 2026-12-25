//! `pass-changes.mts`: the nodes a loop runs each pass, and the names whose value differs from pass to pass.
use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::loop_repeats::names::{
    body_declared_names, callee_name, descendants, is_function, item_names, pass_roots, pattern_names,
};
use crate::typescript::rules::loop_repeats::polling::outer_names;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use std::cell::RefCell;
use std::collections::HashSet;

const RESIZING_METHODS: [&str; 7] = ["shift", "pop", "splice", "push", "unshift", "next", "dequeue"];

pub fn pass_nodes<'v>(repeated: Node<'v>) -> Vec<Node<'v>> {
    pass_roots(repeated)
        .into_iter()
        .flat_map(|root| descendants(root, is_function))
        .collect()
}

pub fn target_names(target: Option<Node>) -> Vec<String> {
    let mut names = pattern_names(target);
    names.push(callee_name(target));
    names.retain(|name| !name.is_empty());
    names
}

/// `writtenTarget`: the variable, pattern or property the node assigns, counts up or resizes.
pub fn written_target<'v>(node: Node<'v>) -> Option<Node<'v>> {
    match node.kind() {
        "AssignmentExpression" => node.node("left"),
        "UpdateExpression" => node.node("argument"),
        "CallExpression" => {
            let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"))?;
            let resizes = RESIZING_METHODS.contains(&callee_name(Some(callee)).as_str());
            callee.node("object").filter(|_| resizes)
        }
        _ => None,
    }
}

fn written_names(node: Node) -> Vec<String> {
    target_names(written_target(node))
}

pub fn own_names(found: &Site) -> HashSet<String> {
    let mut names = item_names(found);
    names.extend(body_declared_names(found.node()));
    names
}

/// `changingNames`; `None` when the compiler refused.
pub fn changing_names(types: &RefCell<Types>, found: &Site) -> Option<HashSet<String>> {
    let mut names = own_names(found);
    names.extend(pass_nodes(found.node()).into_iter().flat_map(written_names));
    names.extend(outer_names(types, found.node())?);
    Some(names)
}
