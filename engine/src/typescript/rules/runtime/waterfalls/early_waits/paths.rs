//! The member-path helpers of `started-work.mts`: the dotted path of a plain member chain, and the statements that
//! mention a path or touch the object that owns it.
use crate::typescript::rules::runtime::walk::without_nested;
use crate::typescript::rules::support::view::Node;

/// `memberPath`: `a.b.c` or `this.b` for a chain of non-computed named members over a name or `this`.
pub fn member_path(node: Node) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    let mut current = node;
    loop {
        if current.is("ThisExpression") {
            names.push("this".to_string());
            names.reverse();
            return Some(names.join("."));
        }
        if current.is("Identifier") {
            names.push(current.name()?.into_owned());
            names.reverse();
            return Some(names.join("."));
        }
        let property = current.node("property").filter(|property| property.is("Identifier"));
        if !current.is("MemberExpression") || current.flag("computed") {
            return None;
        }
        names.push(property?.name()?.into_owned());
        current = current.node("object")?;
    }
}

/// `mentions`: a member expression anywhere in the statement, nested functions included, has the path.
pub fn mentions(statement: Node, path: &str) -> bool {
    without_nested(statement, &[])
        .into_iter()
        .any(|node| node.is("MemberExpression") && member_path(node).as_deref() == Some(path))
}

fn read_member<'v>(node: Node<'v>, property: &str) -> Option<Node<'v>> {
    let parent = node
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(node))?;
    let named = parent
        .node("property")
        .filter(|named| named.is("Identifier") && !parent.flag("computed"))?;
    (named.name()?.as_ref() != property).then_some(parent)
}

fn is_called_or_changed(member: Node) -> bool {
    let Some(user) = member.parent() else { return false };
    match user.kind() {
        "CallExpression" => user.node("callee") == Some(member),
        "AssignmentExpression" => user.node("left") == Some(member),
        "UpdateExpression" => true,
        _ => false,
    }
}

fn is_plain_read(node: Node, property: &str) -> bool {
    read_member(node, property).is_some_and(|member| !is_called_or_changed(member))
}

/// `touchesOwner`: the statement uses the object that holds the handle other than by reading another property.
pub fn touches_owner(statement: Node, handle: Node) -> bool {
    let owner = handle.node("object").and_then(member_path);
    let property = handle
        .node("property")
        .and_then(|property| property.name())
        .map(|name| name.into_owned())
        .unwrap_or_default();
    without_nested(statement, &[]).into_iter().any(|node| {
        matches!(node.kind(), "ThisExpression" | "Identifier" | "MemberExpression")
            && member_path(node) == owner
            && !is_plain_read(node, &property)
    })
}
