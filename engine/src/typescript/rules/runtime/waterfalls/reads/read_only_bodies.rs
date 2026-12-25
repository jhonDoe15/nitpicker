//! `project-reads/read-only-bodies.mts`: whether a function only reads, by the calls and writes in its body.
use super::super::super::walk::{name_of, walk};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const CHEAP_RECEIVERS: [&str; 5] = ["console", "logger", "log", "Math", "JSON"];
const BODY_READS: [&str; 4] = ["json", "text", "blob", "arrayBuffer"];
const SYNC_TRANSFORMS: [&str; 11] = [
    "map", "filter", "find", "some", "every", "reduce", "flatMap", "slice", "at", "includes", "join",
];

fn pure_statics(object: &str) -> &'static [&'static str] {
    match object {
        "Object" => &["keys", "values", "entries", "fromEntries"],
        "Array" => &["isArray", "from", "of"],
        _ => &[],
    }
}

fn pattern_parts(node: Node) -> Vec<Node> {
    match node.kind() {
        "ArrayPattern" => node.nodes("elements"),
        "ObjectPattern" => node
            .nodes("properties")
            .into_iter()
            .map(|property| {
                if property.is("Property") {
                    property.node("value").unwrap_or(property)
                } else {
                    property
                }
            })
            .collect(),
        "RestElement" => node.node("argument").into_iter().collect(),
        "AssignmentPattern" => node.node("left").into_iter().collect(),
        _ => Vec::new(),
    }
}

fn bound_names(pattern: Node, names: &mut HashSet<String>) {
    let mut pending = vec![pattern];
    let mut at = 0;
    while let Some(node) = pending.get(at).copied() {
        at += 1;
        if node.is("Identifier") {
            names.extend(name_of(Some(node)));
        }
        pending.extend(pattern_parts(node));
    }
}

fn write_target(node: Node) -> Option<Node> {
    match node.kind() {
        "UnaryExpression" if node.text("operator").as_deref() == Some("delete") => node.node("argument"),
        "AssignmentExpression" => node.node("left"),
        "UpdateExpression" => node.node("argument"),
        _ => None,
    }
}

fn writes_outside(node: Node, locals: &HashSet<String>) -> bool {
    let Some(target) = write_target(node) else { return false };
    !target.is("Identifier") || !name_of(Some(target)).is_some_and(|name| locals.contains(&name))
}

fn member_root(start: Node) -> Node {
    let mut current = start;
    while current.is("MemberExpression") {
        let Some(object) = current.node("object") else { break };
        current = object;
    }
    current
}

fn plain_member(call: Node) -> Option<Node> {
    call.node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
}

fn transforms(call: Node) -> bool {
    let Some(callee) = plain_member(call) else { return false };
    let property = callee.node("property");
    let method = property
        .filter(|property| property.is("Identifier"))
        .and_then(|property| name_of(Some(property)));
    if method.is_some_and(|name| SYNC_TRANSFORMS.contains(&name.as_str())) {
        return true;
    }
    let root = callee.node("object").map(member_root);
    if root
        .filter(|root| root.is("Identifier"))
        .and_then(|root| name_of(Some(root)))
        .is_some_and(|name| CHEAP_RECEIVERS.contains(&name.as_str()))
    {
        return true;
    }
    let object = callee
        .node("object")
        .filter(|object| object.is("Identifier"))
        .and_then(|object| name_of(Some(object)));
    object.is_some_and(|object| name_of(property).is_some_and(|name| pure_statics(&object).contains(&name.as_str())))
}

fn reads_body(call: Node) -> bool {
    let Some(callee) = plain_member(call) else { return false };
    let property = callee.node("property").filter(|property| property.is("Identifier"));
    property
        .and_then(|property| name_of(Some(property)))
        .is_some_and(|name| BODY_READS.contains(&name.as_str()))
        && call.nodes("arguments").is_empty()
}

fn awaits_read(node: Node, is_read: &dyn Fn(Node) -> bool) -> bool {
    if !node.is("AwaitExpression") {
        return true;
    }
    node.node("argument")
        .is_some_and(|argument| argument.is("CallExpression") && (is_read(argument) || reads_body(argument)))
}

/// `isReadOnlyBody`: the body makes at least one read, every call in it is a read, a transform or a body read, and it
/// writes nothing outside its own names, yields, throws or awaits anything but a read.
pub fn is_read_only_body(function: Node, is_read: &dyn Fn(Node) -> bool) -> bool {
    let Some(body) = function.node("body") else {
        return false;
    };
    let nodes = walk(body, |_| false);
    let calls: Vec<Node> = nodes.iter().copied().filter(|node| node.is("CallExpression")).collect();
    let mut locals = HashSet::new();
    for node in nodes.iter().filter(|node| node.is("VariableDeclarator")) {
        if let Some(id) = node.node("id") {
            bound_names(id, &mut locals);
        }
    }
    let reads: Vec<Node> = calls.iter().copied().filter(|call| is_read(*call)).collect();
    !reads.is_empty()
        && calls
            .iter()
            .all(|call| transforms(*call) || reads_body(*call) || reads.iter().any(|read| read.contains(*call)))
        && !nodes.iter().any(|node| {
            writes_outside(*node, &locals)
                || node.is("YieldExpression")
                || node.is("ThrowStatement")
                || !awaits_read(*node, is_read)
        })
}
