//! The order javac emits a method's code, which SpotBugs' once-per-method patterns follow when two candidates
//! compete: a `for` update comes after the body, and the `finally` copy javac writes after the try body comes before
//! the catch handlers. Source order is kept everywhere else.
use super::super::idioms::Compiled;
use crate::engine::source::children;
use std::collections::HashSet;
use tree_sitter::Node;

/// Puts every method's nodes in the order javac emits them, so the first of equal findings is SpotBugs' one.
pub fn in_bytecode_order(methods: &mut [Compiled]) {
    for method in methods {
        let nodes = std::mem::take(&mut method.nodes);
        method.nodes = reordered(&nodes);
    }
}

/// The same nodes, each subtree walked in emit order. A node whose parent is not listed starts a subtree, which
/// keeps the initializers javac puts before the body of a constructor in front.
fn reordered<'t>(nodes: &[Node<'t>]) -> Vec<Node<'t>> {
    let listed: HashSet<usize> = nodes.iter().map(Node::id).collect();
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        if !crate::engine::source::parent(*node).is_some_and(|parent| listed.contains(&parent.id())) {
            emit(*node, &listed, &mut out);
        }
    }
    out
}

fn emit<'t>(node: Node<'t>, listed: &HashSet<usize>, out: &mut Vec<Node<'t>>) {
    out.push(node);
    for part in emitted(node) {
        if listed.contains(&part.id()) {
            emit(part, listed, out);
        }
    }
}

/// The children of a node in the order javac writes their code.
pub(in crate::java::spotbugs) fn emitted(node: Node) -> Vec<Node> {
    let mut parts = children(node);
    match node.kind() {
        "for_statement" => {
            let updates: HashSet<usize> = {
                let mut cursor = node.walk();
                node.children_by_field_name("update", &mut cursor)
                    .map(|update| update.id())
                    .collect()
            };
            let (updates, rest): (Vec<Node>, Vec<Node>) =
                parts.into_iter().partition(|part| updates.contains(&part.id()));
            parts = rest;
            parts.extend(updates);
        }
        "try_statement" | "try_with_resources_statement" => {
            let (finals, rest): (Vec<Node>, Vec<Node>) =
                parts.into_iter().partition(|part| part.kind() == "finally_clause");
            let at = rest
                .iter()
                .position(|part| part.kind() == "catch_clause")
                .unwrap_or(rest.len());
            parts = rest;
            parts.splice(at..at, finals);
        }
        _ => {}
    }
    parts
}
