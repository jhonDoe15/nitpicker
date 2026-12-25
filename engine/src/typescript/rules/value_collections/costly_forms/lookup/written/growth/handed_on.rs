//! `written/growth/handed-on.mts`: the other names that a list, or a part of it, gets.
use crate::typescript::rules::loop_repeats::names::pattern_identifiers;
use crate::typescript::rules::repeated_runs::{is_function, member_name, outer_of, unwrapped};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const ITEM_READS: &[&str] = &["at", "entries", "find", "findLast", "values"];
/// The methods that hand each item to their callback first.
pub const ITEM_FIRST: &[&str] = &["every", "filter", "find", "flatMap", "forEach", "map", "some"];

fn calls_one_of(member: Node, methods: &[&str]) -> bool {
    member.is("MemberExpression") && member_name(member).is_some_and(|name| methods.contains(&name.as_str()))
}

/// `partAbove`: the member or item read from a node.
pub fn part_above(node: Node) -> Option<Node> {
    let outer = outer_of(node);
    let parent = outer.parent()?;
    let part = match parent.kind() {
        "MemberExpression" => parent.node("object") == Some(outer),
        "CallExpression" => parent.node("callee") == Some(outer) && calls_one_of(node, ITEM_READS),
        _ => false,
    };
    part.then_some(parent)
}

fn called_function<'v>(scopes: &Scopes<'_, 'v>, callee: Node<'v>) -> Option<Node<'v>> {
    let definition = defs(scopes, Some(callee).filter(|callee| callee.is("Identifier"))?)
        .into_iter()
        .next()?;
    let made = if definition.kind == DefKind::Variable {
        definition.node.node("init")?
    } else {
        definition.node
    };
    is_function(made).then_some(made)
}

fn names_in_call<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>, part: Node<'v>) -> Vec<Node<'v>> {
    let given = call.nodes("arguments");
    if call.node("callee") == Some(part) {
        let callback = given
            .first()
            .copied()
            .filter(|callback| calls_one_of(part, ITEM_FIRST) && is_function(*callback));
        return pattern_identifiers(callback.and_then(|callback| callback.list("params").first().copied().flatten()));
    }
    let index = given.iter().position(|argument| *argument == part);
    let called = call
        .node("callee")
        .map(unwrapped)
        .and_then(|callee| called_function(scopes, callee));
    pattern_identifiers(
        called
            .zip(index)
            .and_then(|(called, index)| called.list("params").get(index).copied().flatten()),
    )
}

/// `namesGiven`: the names that a declaration, a loop, a callback or a called function of the file gives the node.
pub fn names_given<'v>(scopes: &Scopes<'_, 'v>, part: Node<'v>) -> Vec<Node<'v>> {
    let Some(parent) = part.parent() else { return Vec::new() };
    match parent.kind() {
        "CallExpression" => names_in_call(scopes, parent, part),
        "VariableDeclarator" if parent.node("init") == Some(part) => pattern_identifiers(parent.node("id")),
        "ForOfStatement" => {
            let declared = parent.node("left").filter(|left| left.is("VariableDeclaration"));
            let first = declared.and_then(|declared| declared.nodes("declarations").into_iter().next());
            pattern_identifiers(first.map_or_else(|| parent.node("left"), |first| first.node("id")))
        }
        _ => Vec::new(),
    }
}
