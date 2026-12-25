//! `no-replacing-collection-merge`: maps of collections merged by replacing the collection of a key that an earlier
//! source already filled. Ported from `no-replacing-collection-merge.mts`.
use super::{collection_valued_target, nullish_unwrapped};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::{Repeat, innermost_repeat};
use crate::typescript::rules::repeated_runs::{called_member, member_name, some_node, unwrapped};
use crate::typescript::rules::signatures::callee_name;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-replacing-collection-merge";

struct Merge<'v> {
    target: Node<'v>,
    sources: Node<'v>,
}

fn message(call: &str, target: &str) -> String {
    format!(
        "`{call}` merges into `{target}`, whose values are collections, by replacing the whole collection of a key that an earlier source \
         already filled, so the values of a key seen twice are lost and the result depends on the order of the sources. Merge the values \
         instead: get the collection of the key and add to it, creating it when it is missing."
    )
}

fn name(node: Option<Node>) -> Option<String> {
    node.filter(|node| node.is("Identifier"))
        .and_then(|node| node.name())
        .map(|name| name.into_owned())
}

fn named_pair(key: Option<Node>, value: Option<Node>) -> Option<(String, String)> {
    Some((name(key)?, name(value)?))
}

fn loop_pair(statement: Node) -> Option<(String, String)> {
    let left = statement.node("left").filter(|left| left.is("VariableDeclaration"))?;
    let pattern = left
        .nodes("declarations")
        .first()?
        .node("id")
        .filter(|id| id.is("ArrayPattern"))?;
    let elements = pattern.list("elements");
    named_pair(elements.first().copied().flatten(), elements.get(1).copied().flatten())
}

fn callback_pair(node: Node) -> Option<(String, String)> {
    let params = node.list("params");
    let call = node.parent().filter(|call| call.is("CallExpression"))?;
    (callee_name(call).as_deref() == Some("forEach"))
        .then(|| named_pair(params.get(1).copied().flatten(), params.first().copied().flatten()))
        .flatten()
}

fn entry_pair(repeat: Repeat) -> Option<(String, String)> {
    if repeat.node.is("ForOfStatement") {
        loop_pair(repeat.node)
    } else {
        callback_pair(repeat.node)
    }
}

fn reads_target(area: Node, target: Node) -> bool {
    let wanted = unwrapped(target);
    some_node(area, &mut |node| {
        let member = if node.is("CallExpression") {
            called_member(node)
        } else {
            None
        };
        member.is_some_and(|member| {
            let owner = member.node("object").map(unwrapped);
            matches!(member_name(member).as_deref(), Some("get" | "has"))
                && owner.is_some_and(|owner| {
                    owner.is("Identifier") && wanted.is("Identifier") && owner.name() == wanted.name()
                })
        })
    })
}

fn is_entry_set(call: Node, pair: &(String, String)) -> bool {
    let arguments = call.nodes("arguments");
    arguments.len() == 2
        && name(Some(arguments[0])).as_ref() == Some(&pair.0)
        && name(Some(arguments[1])).as_ref() == Some(&pair.1)
}

fn set_merge(call: Node) -> Option<Merge> {
    let member = called_member(call).filter(|member| member_name(*member).as_deref() == Some("set"))?;
    let repeat = innermost_repeat(call)?;
    let pair = entry_pair(repeat)?;
    if !is_entry_set(call, &pair) || reads_target(repeat.node, member.node("object")?) {
        return None;
    }
    Some(Merge {
        target: member.node("object")?,
        sources: innermost_repeat(repeat.node)?.node,
    })
}

fn assign_merge(call: Node) -> Option<Merge> {
    let arguments = call.nodes("arguments");
    let callee = nullish_unwrapped(call.node("callee")?);
    let plain = callee.is("MemberExpression")
        && name(callee.node("object")).as_deref() == Some("Object")
        && member_name(callee).as_deref() == Some("assign")
        && arguments.len() == 2;
    let repeat = innermost_repeat(call)?;
    (plain && !arguments[1].is("ObjectExpression")).then(|| Merge {
        target: arguments[0],
        sources: repeat.node,
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let of = |node: Node| &text[node.start() as usize..node.end() as usize];
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(merge) = set_merge(call).or_else(|| assign_merge(call)) else {
            continue;
        };
        let declarator = collection_valued_target(scopes, merge.target);
        if declarator.is_some_and(|declarator| !merge.sources.contains(declarator)) {
            found.push((call, message(of(call.node("callee").unwrap_or(call)), of(merge.target))));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
