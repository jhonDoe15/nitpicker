//! An effect that remembers it has run: it writes a state or a ref and a condition of its own reads it back, so
//! a run that changes nothing stops at that condition.
use crate::typescript::rules::react::{defs_of, name_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

/// The value of the pair `[value, write] = hook()` whose second element is what `callee` names.
fn written_value(scopes: &Scopes, callee: Node) -> Option<String> {
    let definitions = defs_of(scopes, callee)?;
    definitions.iter().filter(|definition| definition.kind == DefKind::Variable).find_map(|definition| {
        let pattern = definition.node.node("id").filter(|id| id.is("ArrayPattern"))?;
        let elements = pattern.list("elements");
        let written = elements.get(1).copied().flatten() == Some(definition.name);
        let value = elements.first().copied().flatten().filter(|_| written)?;
        name_of(Some(value))
    })
}

fn current_of(node: Node) -> Option<String> {
    let current = node.is("MemberExpression") && name_of(node.node("property")).as_deref() == Some("current");
    current.then(|| name_of(node.node("object"))).flatten()
}

fn written<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<String> {
    match node.kind() {
        "CallExpression" => {
            let callee = node.node("callee").filter(|callee| callee.is("Identifier"))?;
            written_value(scopes, callee)
        }
        "AssignmentExpression" => node.node("left").and_then(current_of),
        _ => None,
    }
}

fn condition(node: Node) -> Option<Node> {
    match node.kind() {
        "IfStatement" | "ConditionalExpression" => node.node("test"),
        "LogicalExpression" => node.node("left"),
        _ => None,
    }
}

fn reads(test: Node, names: &[String]) -> bool {
    std::iter::once(test).chain(test.descendants()).any(|part| {
        part.is("Identifier") && name_of(Some(part)).is_some_and(|name| names.contains(&name))
    })
}

pub fn latched<'s>(scopes: &Scopes<'_, 's>, callback: Node<'s>) -> bool {
    let inside = callback.descendants();
    let mut names: Vec<String> = inside.iter().filter_map(|node| written(scopes, *node)).collect();
    if !names.is_empty() {
        for declarator in inside.iter().filter(|node| node.is("VariableDeclarator")) {
            if declarator.node("init").is_some_and(|init| reads(init, &names)) {
                names.extend(name_of(declarator.node("id")));
            }
        }
    }
    !names.is_empty() && inside.iter().filter_map(|node| condition(*node)).any(|test| reads(test, &names))
}
