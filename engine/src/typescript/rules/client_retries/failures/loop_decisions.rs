//! Whether a loop decides on another pass outside its `catch`, from something the `catch` stores.
use super::read_names::names_read_by;
use crate::typescript::rules::client_retries::File;
use crate::typescript::rules::client_retries::built_clients::is_empty_value;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

fn grows_from_itself(assignment: Node) -> bool {
    if assignment.text("operator").as_deref() != Some("=") {
        return true;
    }
    let name = assignment
        .node("left")
        .filter(|left| left.is("Identifier"))
        .and_then(|left| left.name());
    let right = assignment.node("right");
    name.is_some() && right.is_some_and(|right| names_read_by(right).any(|read| read.name() == name))
}

pub fn decides_outside<'v>(file: &File<'_, '_, 'v>, handler: Node<'v>, lp: Node<'v>) -> bool {
    let Some(body) = handler.node("body") else { return false };
    let assigned = body.descendants().into_iter().filter(|node| {
        node.is("AssignmentExpression") && !node.node("right").is_some_and(is_empty_value) && !grows_from_itself(*node)
    });
    let set: HashSet<_> = assigned
        .filter_map(|node| node.node("left"))
        .map(|left| file.text(left))
        .collect();
    lp.descendants().into_iter().any(|node| {
        !handler.contains(node)
            && (node.is("Identifier") || node.is("MemberExpression"))
            && set.contains(file.text(node))
    })
}
