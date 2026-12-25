//! `nodesInside` of `executor-sources.mts`: a walk by the visitor keys of typescript-eslint, breadth first.
use crate::typescript::rules::support::view::{Node, Value};

const EXECUTOR_KINDS: [&str; 2] = ["ArrowFunctionExpression", "FunctionExpression"];

/// The node kinds that `isFunctionExpression` accepts.
pub fn is_function_expression(node: Option<Node>) -> bool {
    node.is_some_and(|node| EXECUTOR_KINDS.contains(&node.kind()))
}

/// `isPromiseConstruction`: `new Promise(<function>)`.
pub fn is_promise_construction(node: Node) -> bool {
    node.is("NewExpression")
        && node
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Promise"))
        && is_function_expression(node.list("arguments").first().copied().flatten())
}

/// The children of a node in the order of its visitor keys: source order, but the quasis of a template before its
/// expressions.
pub fn visitor_children<'v>(node: Node<'v>) -> Vec<Node<'v>> {
    let template = matches!(node.kind(), "TemplateLiteral" | "TSTemplateLiteralType");
    let mut found: Vec<(bool, Node<'v>)> = Vec::new();
    for (key, value) in node.fields() {
        let quasi = template && key == "quasis";
        match value {
            Value::Node(index) => found.push((quasi, node.view.at(index))),
            Value::List(..) => {
                for item in node.view.items(value) {
                    if let Value::Node(index) = item {
                        found.push((quasi, node.view.at(*index)));
                    }
                }
            }
            _ => {}
        }
    }
    found.retain(|(_, child)| !child.kind().is_empty());
    if template {
        found.sort_by_key(|(quasi, child)| (!*quasi, child.start()));
    } else {
        found.sort_by_key(|(_, child)| child.start());
    }
    found.into_iter().map(|(_, child)| child).collect()
}

/// `nodesInside`: the root and everything under it, breadth first, leaving out what is inside a nested
/// `new Promise` unless `nested`.
pub fn nodes_inside<'v>(root: Node<'v>, nested: bool) -> Vec<Node<'v>> {
    let mut found = vec![root];
    let mut index = 0;
    while index < found.len() {
        let node = found[index];
        index += 1;
        if !nested && node != root && is_promise_construction(node) {
            continue;
        }
        found.extend(visitor_children(node));
    }
    found
}

/// Whether a node of `nodes_inside(root, nested)` satisfies the test, without listing them.
pub fn any_inside<'v>(root: Node<'v>, nested: bool, test: impl Fn(Node<'v>) -> bool) -> bool {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if test(node) {
            return true;
        }
        if nested || node == root || !is_promise_construction(node) {
            pending.extend(visitor_children(node));
        }
    }
    false
}
