//! The key two branches share when they do the same: names declared inside a branch are numbered, all others count by
//! name.
use crate::near::canonical::canonical_tree;
use crate::near::keys::{EXACT, key_of};
use crate::near::tree::{Node, Text, Tree, with_children};
use std::collections::HashSet;
use std::sync::Arc;

struct Placed<'t> {
    node: &'t Tree,
    parent: Option<usize>,
    /// The place after the last node below this one.
    after: usize,
}

fn place<'t>(node: &'t Tree, parent: Option<usize>, nodes: &mut Vec<Placed<'t>>) {
    let at = nodes.len();
    nodes.push(Placed { node, parent, after: 0 });
    for child in &node.children {
        place(child, Some(at), nodes);
    }
    nodes[at].after = nodes.len();
}

fn declared_name(node: &Node) -> Option<&Tree> {
    if matches!(&*node.kind, "declare" | "foreach" | "parameter") {
        return node.children.get(1);
    }
    let catches = node.is("statement") && node.value_is("catch");
    catches
        .then(|| node.children.len().checked_sub(2).map(|at| &node.children[at]))
        .flatten()
}

/// The place of the node that a declaration's name lives in.
fn scope_of(at: usize, nodes: &[Placed]) -> usize {
    let holds: fn(&Node) -> bool = match &*nodes[at].node.kind {
        "declare" => |node| node.is("block") || node.is("lambda"),
        "parameter" => |node| node.is("lambda"),
        _ => return at,
    };
    let mut scope = at;
    while let Some(parent) = nodes[scope].parent {
        scope = parent;
        if holds(nodes[scope].node) {
            break;
        }
    }
    scope
}

fn is_local(name: &Text, nodes: &[Placed]) -> bool {
    let mut scopes = Vec::new();
    let mut declarations = Vec::new();
    for (at, placed) in nodes.iter().enumerate() {
        if let Some(declared) = declared_name(placed.node).filter(|declared| declared.value.as_ref() == Some(name)) {
            let scope = scope_of(at, nodes);
            scopes.push(scope..nodes[scope].after);
            declarations.push(declared);
        }
    }
    let mut uses = nodes
        .iter()
        .enumerate()
        .filter(|(_, placed)| placed.node.is("name") && placed.node.value.as_ref() == Some(name))
        .peekable();
    let is_declared_first = uses
        .peek()
        .is_some_and(|(_, first)| declarations.iter().any(|declared| Arc::ptr_eq(declared, first.node)));
    is_declared_first && uses.all(|(at, _)| scopes.iter().any(|scope| scope.contains(&at)))
}

/// The names the nodes declare.
pub fn declared_names<'t>(nodes: impl IntoIterator<Item = &'t Tree>) -> HashSet<Text> {
    let names = nodes.into_iter().filter_map(|node| declared_name(node));
    names
        .filter(|name| name.is_bound())
        .filter_map(|name| name.value.clone())
        .collect()
}

pub fn local_names(scope: &Tree) -> HashSet<Text> {
    let mut nodes = Vec::new();
    place(scope, None, &mut nodes);
    let declared = declared_names(nodes.iter().map(|placed| placed.node));
    declared.into_iter().filter(|name| is_local(name, &nodes)).collect()
}

fn with_outer_names(node: &Tree, local: &HashSet<Text>) -> Tree {
    let children = node
        .children
        .iter()
        .map(|child| with_outer_names(child, local))
        .collect();
    if !node.is_bound() || node.value.as_ref().is_some_and(|value| local.contains(value)) {
        return with_children(node, children);
    }
    Arc::new(Node {
        children,
        binding: Some("free".into()),
        value: Some(format!("outer:{}", node.value.as_deref().unwrap_or("undefined")).into()),
        ..Node::clone(node)
    })
}

pub fn branch_key(root: &Tree, local: &HashSet<Text>) -> String {
    key_of(&canonical_tree(with_outer_names(root, local)).tree, &EXACT)
}

/// The key of a branch that stands alone.
pub fn own_key(body: &Tree) -> String {
    branch_key(body, &local_names(body))
}
