//! `url-reads.mts`: `new URL(...)` of which only the parts are read.
use super::global_name;
use crate::typescript::rules::repeated_runs::{member_name, outer_of};
use crate::typescript::rules::repeated_work::is_const_declarator;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const URL_PARTS: &[&str] = &[
    "hash", "host", "hostname", "href", "origin", "password", "pathname", "port", "protocol", "search", "username",
];
const URL_TEXTS: &[&str] = &["toJSON", "toString"];

fn is_pattern_target(parent: Node, outer: Node) -> bool {
    match parent.kind() {
        "ArrayPattern" | "RestElement" => true,
        "AssignmentPattern" | "ForOfStatement" | "ForInStatement" => parent.node("left") == Some(outer),
        "Property" => {
            parent.node("value") == Some(outer) && parent.parent().is_some_and(|pattern| pattern.is("ObjectPattern"))
        }
        _ => false,
    }
}

/// `isAssignmentTarget` of `read-only-uses.mts`.
fn is_assignment_target(node: Node) -> bool {
    let outer = outer_of(node);
    let Some(parent) = outer.parent() else { return false };
    (parent.is("AssignmentExpression") && parent.node("left") == Some(outer))
        || (parent.is("UpdateExpression") && parent.node("argument") == Some(outer))
        || (parent.is("UnaryExpression")
            && parent.text("operator").as_deref() == Some("delete")
            && parent.node("argument") == Some(outer))
        || is_pattern_target(parent, outer)
}

fn is_part_read(node: Node) -> bool {
    let outer = outer_of(node);
    let Some(member) = outer
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(outer))
    else {
        return false;
    };
    let name = member_name(member).unwrap_or_default();
    let wrapped = outer_of(member);
    if let Some(call) = wrapped
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(wrapped))
    {
        return URL_TEXTS.contains(&name.as_str()) && call.list("arguments").is_empty();
    }
    URL_PARTS.contains(&name.as_str()) && !is_assignment_target(member)
}

fn only_parts_read(scopes: &Scopes, node: Node) -> bool {
    if is_part_read(node) {
        return true;
    }
    let Some(declarator) = outer_of(node)
        .parent()
        .filter(|declarator| is_const_declarator(*declarator))
    else {
        return false;
    };
    let Some(id) = declarator.node("id").filter(|id| id.is("Identifier")) else {
        return false;
    };
    let Some(symbol) = variable_of(scopes, id) else {
        return false;
    };
    let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    let references: Vec<Node> = scopes
        .references(symbol)
        .into_iter()
        .map(|reference| reference.identifier)
        .filter(|identifier| !names.contains(identifier))
        .collect();
    !references.is_empty() && references.into_iter().all(is_part_read)
}

/// `isConstantUrlRead`: `new URL(...)` whose result is only read for its parts.
pub fn is_constant_url_read(scopes: &Scopes, node: Node) -> bool {
    node.is("NewExpression")
        && node
            .node("callee")
            .is_some_and(|callee| global_name(scopes, callee, "URL"))
        && only_parts_read(scopes, node)
}
