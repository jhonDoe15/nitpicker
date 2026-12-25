//! Where a node stands in the nodes around it.
use super::super::view::Node;

/// Whether an assignment writes to the node itself; updates and destructuring do not count.
pub fn is_assignment_left(node: Node) -> bool {
    fills(node, "AssignmentExpression", "left")
}

pub fn outermost_member(identifier: Node) -> Node {
    let mut current = identifier;
    while let Some(parent) = current
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(current))
    {
        current = parent;
    }
    current
}

pub fn is_declarator_id(node: Node) -> bool {
    fills(node, "VariableDeclarator", "id")
}

pub fn is_mapped_key(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.is("TSMappedType")
            || (parent.is("TSTypeParameter") && parent.parent().is_some_and(|holder| holder.is("TSMappedType")))
    })
}

pub fn assignment_target(top: Node) -> Option<Node> {
    let parent = top.parent()?;
    if parent.is("VariableDeclarator") && parent.node("init") == Some(top) {
        return parent.node("id");
    }
    if parent.is("AssignmentExpression") && parent.node("right") == Some(top) {
        parent.node("left")
    } else {
        None
    }
}

/// `identifier.parent` is a call of it.
pub fn called_by(identifier: Node) -> Option<Node> {
    identifier
        .parent()
        .filter(|_| fills(identifier, "CallExpression", "callee"))
}

pub fn is_name_slot(node: Node, child: Node) -> bool {
    let plain = !node.flag("computed");
    (plain && node.is("MemberExpression") && node.node("property") == Some(child))
        || (plain && node.is("Property") && node.node("key") == Some(child) && node.node("value") != Some(child))
}

pub fn is_returned(reference: Node) -> bool {
    reference.parent().is_some_and(|parent| {
        parent.is("ReturnStatement") || (parent.is("ArrowFunctionExpression") && parent.node("body") == Some(reference))
    })
}

/// Whether a call, not a `new`, is handed the node.
pub fn is_argument(identifier: Node) -> bool {
    identifier
        .parent()
        .is_some_and(|parent| parent.is("CallExpression") && parent.nodes("arguments").contains(&identifier))
}

pub fn callback_receiver(function: Node) -> Option<Node> {
    let call = function.parent().filter(|call| call.is("CallExpression"))?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    call.nodes("arguments")
        .contains(&function)
        .then(|| callee.node("object"))
        .flatten()
}

/// Whether the node is the `field` of a parent of that kind.
pub fn fills(node: Node, kind: &str, field: &str) -> bool {
    node.parent()
        .is_some_and(|parent| parent.is(kind) && parent.node(field) == Some(node))
}

/// Whether the node is the `field` of a parent of one of the kinds.
pub fn fills_any(node: Node, kinds: &[&str], field: &str) -> bool {
    node.parent()
        .is_some_and(|parent| kinds.contains(&parent.kind()) && parent.node(field) == Some(node))
}

/// The whole of a qualified type name that starts with the identifier.
pub fn whole_type_name(identifier: Node) -> Node {
    let mut current = identifier;
    while let Some(parent) = current.parent().filter(|_| fills(current, "TSQualifiedName", "left")) {
        current = parent;
    }
    current
}
