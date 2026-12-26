//! What a node is made of.
use super::super::view::Node;

/// The one expression a function answers with, when it does nothing else.
pub fn sole_result(function: Node) -> Option<Node> {
    if function.flag("async") || function.flag("generator") {
        return None;
    }
    let body = function.node("body")?;
    if !body.is("BlockStatement") {
        return Some(body);
    }
    match body.nodes("body").as_slice() {
        [only] if only.is("ReturnStatement") => only.node("argument"),
        _ => None,
    }
}

/// A `for` loop has a scope of its own only when its head declares with `let`, `const` or `using`.
pub fn declares_lexically(looped: Node) -> bool {
    is_lexical(looped.node(if looped.is("ForStatement") { "init" } else { "left" }))
}

/// The node and all below it, level by level.
pub fn every_node(root: Node) -> Vec<Node> {
    let mut nodes = vec![root];
    let mut index = 0;
    while index < nodes.len() {
        let children = nodes[index].children();
        nodes.extend(children);
        index += 1;
    }
    nodes
}

pub fn member_root(node: Node) -> Node {
    let mut root = node;
    while let Some(object) = root.node("object").filter(|_| root.is("MemberExpression")) {
        root = object;
    }
    root
}

/// What a call calls: the property of a member, else the callee.
pub fn called_node(node: Node) -> Option<Node> {
    let callee = node.node("callee")?;
    if callee.is("MemberExpression") {
        callee.node("property")
    } else {
        Some(callee)
    }
}

/// `chainOf(start, next)`.
pub fn chain_of<'v>(start: Option<Node<'v>>, next: impl Fn(Node<'v>) -> Option<Node<'v>>) -> Vec<Node<'v>> {
    let mut nodes: Vec<Node> = start.into_iter().collect();
    while let Some(following) = nodes.last().and_then(|last| next(*last)) {
        nodes.push(following);
    }
    nodes
}

pub fn is_concatenation(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("BinaryExpression") && node.text("operator").as_deref() == Some("+"))
}

pub fn is_lexical(declaration: Option<Node>) -> bool {
    declaration.is_some_and(|declaration| {
        declaration.is("VariableDeclaration") && declaration.text("kind").as_deref() != Some("var")
    })
}

/// The object of a method call.
pub fn called_on(node: Node) -> Option<Node> {
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    callee.node("object")
}

/// The parts of a chain that a test joins, in source order.
pub fn joined_parts<'v>(root: Node<'v>, joins: impl Fn(Node<'v>) -> bool) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(part) = pending.pop() {
        if joins(part) {
            pending.extend(part.node("right"));
            pending.extend(part.node("left"));
        } else {
            found.push(part);
        }
    }
    found
}

/// The node and all below it, in source order, without what is below a node that is not entered.
pub fn walk_through<'v>(root: Node<'v>, enters: impl Fn(Node<'v>) -> bool) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        found.push(node);
        if enters(node) {
            pending.extend(node.children().into_iter().rev());
        }
    }
    found
}

pub fn logical_operands<'v>(root: Node<'v>, operator: &str) -> Vec<Node<'v>> {
    joined_parts(root, |part| {
        part.is("LogicalExpression") && part.text("operator").as_deref() == Some(operator)
    })
}
